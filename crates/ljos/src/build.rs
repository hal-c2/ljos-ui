//! Ahead-of-time QML compilation for an application's build script
//! (the non-default `build` feature, for `[build-dependencies]`).
//!
//! The build script compiles the application's QML — imports of its
//! own native modules included — into a pack in `OUT_DIR`; the
//! program embeds the pack with [`include_qml!`](crate::include_qml)
//! and links no parser (ARCHITECTURE.md principle 5). A file that names
//! a property, signal, method or enum key its type does not have fails
//! the build.
//!
//! The compile learns the native types one of two ways:
//!
//! - From the application's type dump file ([`compile_dir_with_types`]),
//!   which the application's own test writes and keeps current
//!   ([`crate::types::check_file`]). The build script runs none of the
//!   application's code, so the native types live in the application's
//!   own crate and the build script depends on `ljos` alone.
//! - From a throwaway Engine the script's `register` function fills
//!   ([`compile_dir`]). A build script cannot use the types of the crate
//!   it builds, so those types then live in a crate of their own that
//!   both the build script and the program depend on.
//!
//! ```no_run
//! // build.rs, with `ljos = { features = ["build"], default-features = false }`
//! // under [build-dependencies]
//! let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
//! ljos::build::compile_dir_with_types(
//!     "qml".as_ref(),
//!     "ljostypes.json".as_ref(),
//!     &out.join("qml.pack"),
//! )
//! .unwrap();
//! ```
//!
//! ```ignore
//! // main.rs
//! ljos::App::new("Hello")
//!     .register(my_app::register)
//!     .source(ljos::include_qml!("qml.pack"))
//!     .root("Main")
//!     .run()?;
//! ```
//!
//! The pack also carries the files under the QML's directories that QML
//! loads: pictures, fonts, models, sounds, films and the data a model
//! reads ([`Options::with_files`] names other kinds, [`Options::without_files`]
//! carries none of them), and every file a module's CMake `RESOURCES` list
//! names, whatever its kind and whatever kinds the build takes (a build
//! that shakes leaves out those nothing names, below). A file
//! whose link leads out of its directory is not carried. The program that runs the pack finds each where the
//! QML names it, relative to the file that names it or at its module's
//! `qrc:/qt/qml/<uri>/` address, with no code of its own
//! ([`register_pack_files`](crate::register_pack_files)). The pack says
//! which of the QML files it was given did not compile and why, those the
//! compile left out (a link, a file that is not UTF-8) among them.
//!
//! The `_to_rust` forms also compile the files' bindings and handlers to
//! Rust (ARCHITECTURE.md §5.4), beside the pack (`qml.pack` and
//! `qml.rs`); the program embeds both, and what the generator refused
//! runs as it would without:
//!
//! ```ignore
//! ljos::App::new("Hello")
//!     .source(ljos::include_qml!("qml.pack"))
//!     .compiled(ljos::include_compiled!("qml.rs"))
//!     .root("Main")
//!     .run()?;
//! ```
//!
//! Beside the pack every build also writes its reach ([`reach_path`]:
//! `reach.json` beside `qml.pack`): what the files
//! reach from the program's root (`Main`, [`Options::with_root`]), by
//! module, file, script and asset, and what a build could not follow
//! (docs/research/14-tree-shaking.md §3). And its registration
//! ([`modules_path`]: `modules.rs` beside `qml.pack`): the program's
//! registration of the standard modules, a `register` function it names
//! in place of the whole of them.
//!
//! A build that shakes ([`Options::with_shake`]) registers in it only the
//! parts of the modules the QML reaches (§3, §6.2), so the code of the
//! others is not linked in, and leaves out of the pack the files nothing
//! reaches: the component files, and the pictures, fonts, models and
//! other files nothing reached names (§7, S6; [`Options::pack_reached`]).
//! Of the files it carries it leaves out what nothing reached uses (§7,
//! S7; [`Options::dead_code`]): the inline components nothing reaches,
//! the exports of a TypeScript module nothing reads, a module nothing
//! reads anything of, whose top level then does not run (docs/DIALECT.md
//! §4.4), and the files' descriptions ([`Options::keeping_docs`] keeps
//! them). An expression of a component it drops is compiled to Rust only
//! where one it keeps has the same text, and so the same function.
//! What a value computed while the program runs names is kept with
//! [`Options::keeping`] (`pages/*.qml`, `img/*.png`); anything else it
//! names is told it was left out. A program that links the compiler keeps
//! everything (ARCHITECTURE.md goal 1): a pack with its sources is never
//! shaken, and keeps its descriptions.
//!
//! The pack carries the application's catalogues, the `.po`, Qt Linguist
//! `.ts` and `.ljl` files in the `i18n` directory beside its QML, as one
//! `.ljl` file per language, which the program installs as it starts
//! ([`Options::catalogues`] says what). A build that shakes writes of each
//! only the messages its QML reaches (§7, S8), every one when a script or
//! a computed key translates a text the pass cannot name, and only the
//! languages [`Options::with_locales`] names when it is told: the program
//! says which language's catalogue was left out when its UI language
//! would use one. It cuts the fonts [`Options::subsetting_font`] names to
//! the characters the QML and the catalogues write out ([`Options::fonts`]
//! says what), keeping the glyph ids, so a character made while the
//! program runs falls back to another face; a font whose glyphs may be
//! drawn other than by their characters, or every one when the program
//! makes a character from its number, is kept whole. A build that does not
//! shake carries every message of every language and every font whole, as
//! a user's edit may write text in any of them.
//!
//! ```ignore
//! // main.rs, beside a pack built with `Options::new().with_shake(Shake::Types)`
//! mod modules {
//!     include!(concat!(env!("OUT_DIR"), "/modules.rs"));
//! }
//! ljos::App::new("Hello")
//!     .register(modules::register)
//!     .source(ljos::include_qml!("qml.pack"))
//!     .root("Main")
//!     .run()?;
//! ```
//!
//! The program's `ljos` then leaves out the feature `standard`, which
//! registers every module whatever the program names.
//!
//! The style the controls are drawn in is chosen as the QML is compiled
//! (`QT_QUICK_CONTROLS_STYLE`, `QT_QUICK_CONTROLS_CONF`), so a shaken
//! build carries that style and its fallback, and of them only the files
//! its QML reaches (§6.4): it writes them beside the pack as
//! [`STYLE_PACK`] and [`STYLES_PACK`], which `modules.rs` embeds in place
//! of every style's files. A style the program may be started with is
//! kept with [`Options::keeping_style`]; started with another of Ljós's,
//! the program says, as an error, that its build left it out. A build
//! that does not shake carries every style.
//!
//! Every build also says what it kept (§7 S9): [`Installed`], written
//! beside the pack as JSON ([`kept_path`]) and into `modules.rs` as
//! `KEPT`, bytes the program carries in a binary form
//! ([`Installed::to_binary`]) that it reads as it reads its pack, with no
//! JSON reader. An update of the program's QML is built
//! with [`Options::for_installed`]'s options and [`Options::update_pack`]
//! writes into it what it reaches ([`Wants`]); the program checks it
//! against `KEPT` before it runs it (`App::update`) and refuses one that
//! reaches what it was built without, naming it ([`Missing`]).
//! [`Options::write_update`] makes the same refusal before the update is
//! written, as `ljos update` does. A build that does not shake has left
//! nothing out, so it takes an update reaching any type of its modules.
//!
//! A program for a device, a microcontroller with no operating system, is
//! no pack: [`Device`] writes its files and what they run as Rust, which
//! the device reads where its flash has them, and the glyphs it draws
//! (docs/research/16-small-devices.md). The firmware's manifest sets the
//! `device` tier, and what the tier does not have fails the build at its
//! line, as `ljos check` says it. The `panel` tier, a Linux machine with a
//! screen and no window system, is built the same way and runs on
//! `ljos_panel`:
//!
//! ```toml
//! [package.metadata.ljos]
//! tier = "device"
//! ```
//!
//! ```ignore
//! // build.rs
//! ljos::build::Device::of_package(env!("CARGO_MANIFEST_DIR"))
//!     .compile_dirs(&["ui".as_ref()], &out)?;
//! ```

mod assets;
mod catalogs;
mod device;
mod fonts;
mod gpu;
mod js_engine;
mod shake;
mod styles;
pub mod tier;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ljos_compiler::reach::ReachFile;
pub use ljos_compiler::reach::{self, Need, Reach};
use ljos_compiler::sources::PackSources;
pub use ljos_engine::update::{Installed, KEPT_FILE, Missing, Wants};
use ljos_engine::{Engine, EngineError, MapSource, TypeDump, TypeDumpError};
use ljos_front::project::ControlsStyle;

pub use self::catalogs::Catalogues;
pub use self::device::{Device, DevicePreview, DeviceProgram, GlyphStyle};
pub use self::fonts::Fonts;
pub use self::gpu::{Gpu, SeeThrough};
pub use self::js_engine::JsEngine;
pub use self::shake::{Crate, Link, Registration, Shake};
pub use self::styles::{Carried, STYLE_PACK, STYLES_PACK, Style};
pub use crate::compile::{AnyType, CompileError, EngineOracle, NativeTypeError};
use crate::compile::{OnError, compile_styled, compile_styled_with_oracle};
use crate::types::WRITE_VAR;
pub use ljos_front::AnyOracle;

/// Where a program that links `ljos` has what its compiled code calls.
const RUNTIME: &str = "::ljos::aot";

/// Why a build script's compile wrote no pack.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The QML did not compile, or a directory could not be read.
    #[error(transparent)]
    Compile(#[from] CompileError),
    /// The type dump file could not be read: the text says what writes it.
    #[error("{}: {source}; the application's test writes it with `{WRITE_VAR}=write cargo test --no-fail-fast`", path.display())]
    TypesUnread {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The QML did not compile against the type dump. The dump is
    /// what the application's test last wrote, so a native type changed
    /// since (a new invokable, property or signal the QML names) fails
    /// here until it is written again, which `cargo build` cannot do:
    /// the text says what does.
    #[error("{source}\n{}: the native types as the application's test last wrote them; if one changed since, write it again with `{WRITE_VAR}=write cargo test --no-fail-fast`", path.display())]
    AgainstTypes {
        path: PathBuf,
        #[source]
        source: CompileError,
    },
    /// The type dump file is not a dump this version reads.
    #[error("{}: {source}; the application's test writes it with `{WRITE_VAR}=write cargo test --no-fail-fast`", path.display())]
    TypesUnreadable {
        path: PathBuf,
        #[source]
        source: TypeDumpError,
    },
    /// The type dump describes a type the compiler cannot be told of.
    #[error("{}: {source}", path.display())]
    NativeTypes {
        path: PathBuf,
        #[source]
        source: NativeTypeError,
    },
    /// A file the pack carries, or a directory it is in, could not be
    /// read.
    #[error("{}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The compiled files do not fit in a pack.
    #[error(transparent)]
    Pack(EngineError),
    /// A catalogue under the QML's `i18n` directory could not be read,
    /// or written as the pack's.
    #[error("{}: {message}", path.display())]
    Catalogue { path: PathBuf, message: String },
    /// The pack could not be written.
    #[error("{}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// A build that shakes met names it could not follow (a type no
    /// import has, a file that is not there): it cannot tell what they
    /// need, so it would leave out what they may be. One a line, after the
    /// file that names it (`Main.qml: Gauge`).
    #[error(
        "{}\nnot found, so a build that shakes cannot tell what they need: import the module that has each, or build with --shake none",
        names.join("\n")
    )]
    Unresolved { names: Vec<String> },
    /// A build that shakes reaches QML that needs a dependency of the
    /// runtime its program is built without ([`Options::linking`]): the
    /// program would run, and say so only when it got there. The
    /// features of `ljos` it needs, by name.
    #[error(
        "the QML this program reaches needs {}, which it is built without: build with --with {} (the features of `ljos` of those names), or with --shake none",
        needs.join(", "),
        needs.join(",")
    )]
    Needs { needs: Vec<String> },
    /// The QML reaches what only a GPU draws, and the program is built to
    /// be drawn by the processor alone ([`Options::without_gpu`]): it
    /// would run, and leave each of these places empty.
    #[error(
        "{0}\nthe program is built without `gl` and `wgpu`, so the processor alone draws it, which cannot draw that: build with one of those features of `ljos` (`gl` on Linux), or leave it out"
    )]
    NeedsGpu(Gpu),
    /// An update reaches what the program it is for was built without
    /// ([`Options::write_update`]): the program would refuse it.
    #[error(transparent)]
    Refused(#[from] Box<Missing>),
    /// An update key is not one ([`Options::with_update_key`]).
    #[error(
        "{key:?} is not an update key: a key is the 64 hex digits of an ed25519 public key, as `ljos update --new-key` writes into its `.pub` file"
    )]
    UpdateKey { key: String },
    /// The program takes only updates signed with its key, and this one
    /// was not given a key to sign with ([`Options::signing`]).
    #[error(
        "the program takes only updates signed with its key {key}: sign this one with --sign and the program's key file (`ljos update --sign KEYFILE`)"
    )]
    Unsigned { key: String },
    /// The key an update would be signed with is not the program's.
    #[error(
        "the key {found} is not the key the program takes updates signed with ({key}): sign it with the program's key file"
    )]
    OtherKey { found: String, key: String },
    /// The tier of the package a [`Device`] is built for is not known.
    #[error(transparent)]
    Tier(#[from] tier::TierError),
    /// No `Cargo.toml` says that a [`Device`]'s package is for one.
    #[error("{}: no Cargo.toml here or above, whose {SET_DEVICE} says what the program is for", package.display())]
    NoManifest { package: PathBuf },
    /// The package's manifest sets a tier that [`Device`] does not build.
    #[error("{}", not_a_device(manifest, *set))]
    NotADevice { manifest: PathBuf, set: tier::Tier },
    /// None of a [`Device`]'s directories has the file its program is made
    /// from.
    #[error(
        "no {root} in {}: a program for a device is made from it (`Device::with_root` names another)",
        dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>().join(", ")
    )]
    NoRoot { root: String, dirs: Vec<PathBuf> },
    /// The glyphs of a [`Device`]'s program could not be baked.
    #[error("the glyphs: {0}")]
    Glyphs(#[from] ljos_glyphs_bake::BakeError),
    /// A [`Device`]'s program shows characters no font draws, which the
    /// device, with no other font to look in, would show as the
    /// replacement glyph.
    #[error(
        "no font draws {}, which the program shows: put a font file that has {} beside its files, or write another character",
        characters.iter().map(|&c| format!("{c:?} (U+{:04X})", u32::from(c))).collect::<Vec<_>>().join(", "),
        if characters.len() == 1 { "it" } else { "them" }
    )]
    Unbaked { characters: BTreeSet<char> },
    /// A file of a [`Device`]'s program holds what flash cannot.
    #[error(transparent)]
    Placed(#[from] ljos_compiler::aot::Unplaced),
}

/// The lines that make a package one for a device, or a panel.
const SET_DEVICE: &str =
    "`tier = \"device\"` under `[package.metadata.ljos]`, or `tier = \"panel\"`";

fn not_a_device(manifest: &Path, set: tier::Tier) -> String {
    let built = if set.is_built() {
        ""
    } else {
        ", which is not built yet"
    };
    format!(
        "{}: the program is of the \"{set}\" tier{built}, and this builds one for a device or a panel: write {SET_DEVICE}",
        manifest.display()
    )
}

/// Compiles every `.qml` file under `dir` into the pack `out`, against
/// the table of types plus what `register` registers; see
/// [`compile_dirs`].
pub fn compile_dir(dir: &Path, register: impl Fn(&Engine), out: &Path) -> Result<(), BuildError> {
    compile_dirs(&[dir], register, out)
}

/// Compiles every `.qml` file under each of `dirs` (keyed from its own
/// root, as [`App::qml_dirs`](crate::App::qml_dirs) reads them) into
/// the pack `out`. The types known are the table's and those
/// `register` puts on a throwaway Engine that also holds the standard
/// modules, as the program's Engine will. Any file with an error fails
/// the compile with every error, one a line: what ships is clean.
/// Prints `cargo:rerun-if-changed` for every directory and file read,
/// so the script runs again when the QML changes.
pub fn compile_dirs(
    dirs: &[&Path],
    register: impl Fn(&Engine),
    out: &Path,
) -> Result<(), BuildError> {
    Options::default().compile_dirs(dirs, register, out)
}

/// [`compile_dirs`], and the files' bindings and handlers compiled to
/// Rust in `out` with the extension `rs`, for
/// [`include_compiled!`](crate::include_compiled). What the generator
/// compiled and refused, by file, comes back.
pub fn compile_dirs_to_rust(
    dirs: &[&Path],
    register: impl Fn(&Engine),
    out: &Path,
) -> Result<Vec<CompiledFile>, BuildError> {
    Options::default().compile_dirs_to_rust(dirs, register, out)
}

/// The files compiled against the standard modules, `crates` and what
/// `register` registers, and the Engine they were compiled against: what
/// a build keeps is read from its registration.
fn registered_source(
    dirs: &[&Path],
    crates: &[Crate],
    register: impl Fn(&Engine),
    style: Option<ControlsStyle>,
) -> Result<(MapSource, EngineOracle, Engine), BuildError> {
    let engine = crate::engine();
    for krate in crates {
        (krate.register)(&engine);
    }
    register(&engine);
    let oracle = EngineOracle::from_engine(&engine);
    let source = compile_styled_with_oracle(dirs, (&oracle).into(), style, OnError::Fail)?;
    Ok((source, oracle, engine))
}

/// Compiles every `.qml` file under `dir` into the pack `out`, against
/// the table of types plus the native types the type dump file `types`
/// describes; see [`compile_dirs_with_types`].
pub fn compile_dir_with_types(dir: &Path, types: &Path, out: &Path) -> Result<(), BuildError> {
    compile_dirs_with_types(&[dir], types, out)
}

/// [`compile_dirs`] against a type dump file in place of a `register`
/// function: the native types are those `types` describes (written by
/// [`crate::types::check_file`]), over the toolkit's own. Runs none of
/// the application's code. Any file with an error fails the compile,
/// unless `LJOS_TYPES=write` is set: then the file is being written
/// again, and a QML file that does not compile against the old one is
/// packed as a failure (it fails where it is made) and reported as a
/// warning, so that the application builds and its test can write the
/// new file.
pub fn compile_dirs_with_types(dirs: &[&Path], types: &Path, out: &Path) -> Result<(), BuildError> {
    Options::default().compile_dirs_with_types(dirs, types, out)
}

/// [`compile_dirs_with_types`], and the files' bindings and handlers
/// compiled to Rust in `out` with the extension `rs`; see
/// [`compile_dirs_to_rust`].
pub fn compile_dirs_with_types_to_rust(
    dirs: &[&Path],
    types: &Path,
    out: &Path,
) -> Result<Vec<CompiledFile>, BuildError> {
    Options::default().compile_dirs_with_types_to_rust(dirs, types, out)
}

/// The kinds of files a pack carries unless its build says otherwise
/// ([`Options::with_files`]), by extension: those a QML type loads. A
/// picture (`Image`, `BorderImage`, `AnimatedImage`, a texture), a font
/// (`FontLoader`), a model or its buffers (`RuntimeLoader`, a `Model`'s
/// mesh), a sound or a film, a document (`PdfDocument`), the data a
/// model reads (`XmlListModel`, `JsonListModel`, a Lottie animation) and
/// a shader, compiled or as source (a `ShaderEffect`'s, a shader file a
/// type is made of).
// One line a kind, so that each comment heads its own.
#[rustfmt::skip]
pub const FILE_KINDS: &[&str] = &[
    // Pictures.
    "png", "jpg", "jpeg", "gif", "bmp", "svg", "svgz", "webp", "ico", "tga", "tif", "tiff", "pbm",
    "pgm", "ppm", "ktx", "ktx2", "hdr", "exr", "astc", "pkm", "dds",
    // Fonts.
    "ttf", "otf", "ttc", "otc", "woff", "woff2",
    // Models and their buffers.
    "glb", "gltf", "bin", "obj", "mesh",
    // Sound and film.
    "wav", "mp3", "ogg", "oga", "opus", "flac", "m4a", "aac", "mp4", "m4v", "webm", "mkv", "mov",
    // Documents and data.
    "pdf", "json", "xml",
    // Shaders, compiled and as source.
    "ljsh", "wgsl", "frag", "vert",
];

/// How a pack is written: whether it carries the sources its files were
/// compiled from, for a program whose users change it while it runs (the
/// feature `user-qml`, ARCHITECTURE.md §12.1). Its methods are the
/// module's functions.
///
/// ```no_run
/// // build.rs
/// # let out = std::path::Path::new("qml.pack");
/// ljos::build::Options::new()
///     .with_sources()
///     .compile_dirs_with_types(&["qml".as_ref()], "ljostypes.json".as_ref(), out)
///     .unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct Options {
    sources: bool,
    /// The extensions of the files under the QML's directories the pack
    /// carries, lower case and without the dot.
    files: Vec<String>,
    /// The key of the file the reach reads the program from.
    root: String,
    shake: Shake,
    /// Patterns of the files and types kept whatever reaches them
    /// (`pages/*.qml`, `QtQuick.Canvas`).
    keep: Vec<String>,
    /// The styles kept whatever the QML was compiled for
    /// ([`keeping_style`](Self::keeping_style)), as Qt names them.
    styles: Vec<String>,
    /// The crates the program registers whole, which `modules.rs` names.
    crates: Vec<Crate>,
    /// The dependencies of the runtime the program links
    /// ([`linking`](Self::linking)), or none when the build script did not
    /// say: then nothing is checked.
    linked: Option<BTreeSet<Need>>,
    /// Whether the program links the JS engine (QuickJS), which a kept set
    /// of a [`linking`](Self::linking) build records among its needs: one
    /// built without it refuses an update that needs it
    /// ([`without_js`](Self::without_js)).
    js: bool,
    /// Whether the program can draw on a GPU
    /// ([`without_gpu`](Self::without_gpu)).
    gpu: bool,
    /// Whether an update this builds names the JS engine among what it
    /// needs, when a file of it needs the engine: not for a program whose
    /// kept set does not record it ([`Installed::records_js`]), which would
    /// refuse the update though it links the engine.
    update_names_js: bool,
    /// Whether the pack drops the files' descriptions
    /// ([`stripping_docs`](Self::stripping_docs)), or none when the build
    /// script did not say: then a shaken pack does.
    strip_docs: Option<bool>,
    /// The locales a shaken program ships the catalogues of
    /// ([`with_locales`](Self::with_locales)), or none when the build
    /// script did not say: then every one.
    locales: Option<BTreeSet<String>>,
    /// Patterns of the fonts a shaken pack cuts to the characters its
    /// program writes out ([`subsetting_font`](Self::subsetting_font)).
    subset: Vec<String>,
    /// The crates the QML is compiled against that `modules.rs` leaves
    /// out: the shared runtime loads each from the set when a file
    /// imports it (docs/research/15-runtime-modules.md §4).
    loaded: Vec<Crate>,
    /// The public key, as lower-case hex, the program takes updates signed
    /// with ([`with_update_key`](Self::with_update_key)).
    update_key: Option<String>,
    /// The key an update is signed with ([`signing`](Self::signing)).
    signing: Option<Seed>,
    /// Whether cargo is asked to watch the QML's directories
    /// ([`without_watching`](Self::without_watching)).
    watching: bool,
}

/// A signing key's seed, which never shows in a build's debug output.
#[derive(Clone)]
struct Seed([u8; ljos_engine::update::signed::SEED_LEN]);

impl std::fmt::Debug for Seed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Seed(..)")
    }
}

/// What a shaken build leaves out of the files it carries
/// ([`Options::dead_code`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeadCode {
    /// Nothing: a build that does not shake, a malleable one among them,
    /// whose users may name any component or export as it runs.
    Kept,
    /// What a shaken build drops, sorted.
    Dropped {
        /// By file (`Main.qml`), the inline components nothing reaches:
        /// each stays in the file by its name, with nothing in it.
        components: BTreeMap<String, BTreeSet<String>>,
        /// By module (`logic.lts`), the exports nothing reads.
        exports: BTreeMap<String, BTreeSet<String>>,
        /// The modules nothing reads anything of, whose top level does not
        /// run (docs/DIALECT.md §4.4).
        skipped: BTreeSet<String>,
    },
}

impl DeadCode {
    /// The line a build's report says it in: `keeps every component and
    /// export`, `drops no components or exports`, or `drops Main.qml Old,
    /// logic.lts cube, unread.lts (not run)`.
    pub fn line(&self) -> String {
        let DeadCode::Dropped {
            components,
            exports,
            skipped,
        } = self
        else {
            return "keeps every component and export".to_owned();
        };
        let mut dropped = Vec::new();
        for (file, names) in components {
            dropped.extend(names.iter().map(|name| format!("{file} {name}")));
        }
        for (module, names) in exports {
            dropped.extend(names.iter().map(|name| format!("{module} {name}")));
        }
        dropped.extend(skipped.iter().map(|module| format!("{module} (not run)")));
        if dropped.is_empty() {
            "drops no components or exports".to_owned()
        } else {
            format!("drops {}", dropped.join(", "))
        }
    }

    /// Of the file `name` (`Main.qml`), the inline components dropped.
    fn components_of(&self, name: &str) -> Option<&BTreeSet<String>> {
        match self {
            DeadCode::Kept => None,
            DeadCode::Dropped { components, .. } => components.get(name),
        }
    }
}

/// What a build carries of the files under its QML's directories
/// ([`Options::carried_files`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CarriedFiles {
    /// Every one: a build that does not shake, a malleable one among
    /// them, whose users may name any file as it runs.
    Every,
    /// What a shaken build carries and what it leaves out, each by its
    /// path from its directory's root (`img/sun.png`), sorted.
    Reached {
        carried: BTreeSet<String>,
        left_out: BTreeSet<String>,
    },
}

impl CarriedFiles {
    /// The line a build's report says it in: `carries every file`,
    /// `leaves out img/a.png, img/b.png`, or `leaves out no files`.
    pub fn line(&self) -> String {
        match self {
            CarriedFiles::Every => "carries every file".to_owned(),
            CarriedFiles::Reached { left_out, .. } if left_out.is_empty() => {
                "leaves out no files".to_owned()
            }
            CarriedFiles::Reached { left_out, .. } => {
                let files: Vec<&str> = left_out.iter().map(String::as_str).collect();
                format!("leaves out {}", files.join(", "))
            }
        }
    }
}

/// The files a pack carries before a build that shakes leaves any out
/// ([`Options::gather`]).
struct Gathered {
    /// Each by its key: where it is, and whether a build that shakes may
    /// leave it out.
    carried: BTreeMap<String, (PathBuf, bool)>,
    /// Each `qrc:` address, with the key of the file it names.
    addresses: BTreeMap<String, String>,
}

/// The file that claims an address in a pack ([`Options::pack`]).
struct Claim {
    /// How strongly: the length of the module's address, or the most for
    /// a file a build lists.
    rank: usize,
    /// Which of the directories it was found under.
    at: usize,
    /// Its path from that directory's root, as a key.
    file: String,
    path: PathBuf,
}

impl Default for Options {
    /// Sources when the build's own `ljos` has `user-qml` (or
    /// `user-qml-module`) on: a build
    /// script that names the feature builds for a program that has it.
    /// `dev` turns `user-qml` on too, and so does any other crate's
    /// build-dependency on `ljos` with either feature in the same build,
    /// as Cargo unifies them: a program that ships without its sources
    /// says so with [`without_sources`](Self::without_sources), one that
    /// ships with them with [`with_sources`](Self::with_sources).
    fn default() -> Self {
        Self {
            sources: cfg!(feature = "user-qml-module"),
            files: FILE_KINDS.iter().map(|&kind| kind.to_owned()).collect(),
            root: "Main".to_owned(),
            shake: Shake::None,
            keep: Vec::new(),
            styles: Vec::new(),
            crates: Vec::new(),
            linked: None,
            js: true,
            gpu: true,
            update_names_js: true,
            strip_docs: None,
            locales: None,
            subset: Vec::new(),
            loaded: Vec::new(),
            update_key: None,
            signing: None,
            watching: true,
        }
    }
}

impl Options {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The pack carries the text of every QML file, script, declaration
    /// and `qmldir` it was compiled from, deflated, after its files: what
    /// a user's file is compiled against. A program without `user-qml`
    /// never reads them.
    #[must_use]
    pub fn with_sources(mut self) -> Self {
        self.sources = true;
        self
    }

    /// The pack carries its compiled files alone.
    #[must_use]
    pub fn without_sources(mut self) -> Self {
        self.sources = false;
        self
    }

    /// The build script does not ask cargo to run it again when a file
    /// under the QML's directories changes. For a build that writes below
    /// them (an application's own `target/`), which would ask for itself
    /// each time: the script then watches something else that tells its
    /// files have changed.
    #[must_use]
    pub fn without_watching(mut self) -> Self {
        self.watching = false;
        self
    }

    fn watch(&self, dirs: &[&Path]) {
        if self.watching {
            for dir in dirs {
                rerun_if_changed(dir);
            }
        }
    }

    /// The pack carries the files under the QML's directories with these
    /// extensions (`png`, any case), in place of [`FILE_KINDS`].
    #[must_use]
    pub fn with_files<'a>(mut self, kinds: impl IntoIterator<Item = &'a str>) -> Self {
        self.files = kinds
            .into_iter()
            .map(|kind| kind.trim_start_matches('.').to_ascii_lowercase())
            .collect();
        self
    }

    /// The pack carries no files besides the QML and those a module's
    /// build keeps inside the program (`RESOURCES`), which the QML names by
    /// their `qrc:` addresses whatever their kind.
    #[must_use]
    pub fn without_files(mut self) -> Self {
        self.files.clear();
        self
    }

    /// The program takes only updates signed with the key whose public
    /// half `hex` spells, 64 hex digits as `ljos update --new-key` writes
    /// into its `.pub` file (ARCHITECTURE §12.2): its kept set
    /// ([`Installed::update_key`]) says so, and `ljos update` refuses up
    /// front to make an update for it that is not signed with the key.
    /// Such a program needs the JS engine for what tier 0 and tier 1 do
    /// not run of its own files ([`js_engine`](Self::js_engine)), as its
    /// updates will. Fails on what is not a key.
    pub fn with_update_key(mut self, hex: &str) -> Result<Self, BuildError> {
        use ljos_engine::update::signed;
        let key = signed::from_hex(hex).ok_or_else(|| BuildError::UpdateKey {
            key: hex.trim().to_owned(),
        })?;
        self.update_key = Some(signed::to_hex(&key));
        Ok(self)
    }

    /// An update this build writes ([`write_update`](Self::write_update))
    /// is signed with the key of `seed`, the 32 bytes a key file of `ljos
    /// update --new-key` holds as hex.
    #[must_use]
    pub fn signing(mut self, seed: [u8; ljos_engine::update::signed::SEED_LEN]) -> Self {
        self.signing = Some(Seed(seed));
        self
    }

    /// The reach ([`reach_path`]) reads what the program reaches from the file keyed
    /// `root` (`Main`, as [`App::root`](crate::App::root) names it) in
    /// place of `Main`. Without such a file every file is a root and none
    /// is unreached.
    #[must_use]
    pub fn with_root(mut self, root: impl Into<String>) -> Self {
        self.root = root.into();
        self
    }

    /// The program registers of the standard modules what `shake` says
    /// (`modules.rs`), and its pack leaves out the files nothing reaches
    /// from the root. A pack with its sources is never shaken: what its
    /// users write may name anything (ARCHITECTURE.md goal 1).
    #[must_use]
    pub fn with_shake(mut self, shake: Shake) -> Self {
        self.shake = shake;
        self
    }

    /// A build that shakes keeps the files (`pages/*.qml`, `img/*.png`,
    /// a module's file by its `qrc:` address) and the types
    /// (`QtQuick.Canvas`, `QtQuick.*`) `pattern` names, where `*` stands
    /// for any run of characters, whatever reaches them: what a value
    /// computed while the program runs names.
    #[must_use]
    pub fn keeping(mut self, pattern: impl Into<String>) -> Self {
        self.keep.push(pattern.into());
        self
    }

    /// A build that shakes carries every file of the style `name`
    /// (`Universal`, as Qt names it) whatever its QML was compiled for,
    /// so the program started with `QT_QUICK_CONTROLS_STYLE=name` is not
    /// told its build left the style out. It is
    /// `keeping("QtQuick/Controls/<name>/*")`, and names the style among
    /// those the build carries. The program is still drawn in the style
    /// its QML was compiled for, as every Ljós program is.
    #[must_use]
    pub fn keeping_style(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.keep.push(format!("QtQuick/Controls/{name}/*"));
        if !self.styles.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            self.styles.push(name);
        }
        self
    }

    /// The program also registers `crates` whole (`ljos_quick3d`): the
    /// QML is compiled against them, and `modules.rs` registers them after
    /// the standard modules.
    #[must_use]
    pub fn registering(mut self, crates: &[Crate]) -> Self {
        self.crates.extend_from_slice(crates);
        self
    }

    /// The program links `needs` of the runtime's optional dependencies
    /// (the features of `ljos` of their names, [`Need::feature`]): a build
    /// that shakes fails, naming the features, when its QML needs one of
    /// the others. The `ljos` a build script builds with is its own, not
    /// the program's, so the script says what the program turns on; see
    /// [`linking_cargo_features`](Self::linking_cargo_features).
    #[must_use]
    pub fn linking(mut self, needs: impl IntoIterator<Item = Need>) -> Self {
        self.linked = Some(needs.into_iter().collect());
        self
    }

    /// The program is built without the JS engine (`ljos`'s `js` feature
    /// off; features/tooling/no-js-engine.feature). What its QML and
    /// scripts would need the engine for, a build that shakes writes as
    /// Rust into its `modules.rs` ([`compile_dirs`](Self::compile_dirs)),
    /// where the generator can ([`js_engine`](Self::js_engine) names what
    /// it cannot). A kept set of a [`linking`](Self::linking) build says
    /// the engine is left out, and an update that needs it is refused, its
    /// places named, before it is written: an update brings no Rust. As
    /// with [`linking`](Self::linking), the build script says it of the
    /// program, as its own `ljos` is not the program's.
    #[must_use]
    pub fn without_js(mut self) -> Self {
        self.js = false;
        self
    }

    /// The program is built without a painter for a GPU (`ljos`'s `gl`
    /// and `wgpu` features off, on a platform where that leaves the
    /// processor alone): QML that reaches a `ShaderEffect` or a 3D view is
    /// refused, its line named ([`BuildError::NeedsGpu`]), whether the
    /// build shakes or not. A window written to be seen through is drawn
    /// over black, and Cargo warns of its line. As with [`linking`](Self::linking), the build
    /// script says it of the program.
    ///
    /// DECISION: an update of such a program is not refused for one. The
    /// program draws the rest of it, and its log says what was left out.
    #[must_use]
    pub fn without_gpu(mut self) -> Self {
        self.gpu = false;
        self
    }

    /// [`linking`](Self::linking) what the program's package turns on of
    /// its own features named as the dependencies are (`network`, `regex`,
    /// `markdown`), each forwarding to `ljos`'s feature of the name: what
    /// Cargo tells the package's build script (`CARGO_FEATURE_NETWORK`).
    /// A package feature named `standard` links all three, as `ljos`'s
    /// does. A program that turns `ljos/network` on in its `[dependencies]`
    /// rather than through a feature of its own calls
    /// [`linking`](Self::linking) itself: its build script is not told.
    #[must_use]
    pub fn linking_cargo_features(self) -> Self {
        if std::env::var_os("CARGO_FEATURE_STANDARD").is_some() {
            return self.linking(Need::ALL);
        }
        let on = Need::ALL.into_iter().filter(|need| {
            let var = format!("CARGO_FEATURE_{}", need.feature().to_ascii_uppercase());
            std::env::var_os(var).is_some()
        });
        self.linking(on)
    }

    /// The pack drops the files' `///` descriptions (docs/DIALECT.md §4.26):
    /// nothing that runs reads them, and the code compiled ahead of time
    /// for a file is the same with them or without. A shaken pack drops
    /// them unless told [`keeping_docs`](Self::keeping_docs); a pack with
    /// its sources never does, as its users' tools read them.
    #[must_use]
    pub fn stripping_docs(mut self) -> Self {
        self.strip_docs = Some(true);
        self
    }

    /// The pack carries the files' descriptions, shaken or not: a program
    /// that shows them (an inspector's).
    #[must_use]
    pub fn keeping_docs(mut self) -> Self {
        self.strip_docs = Some(false);
        self
    }

    /// A build that shakes carries the catalogues of `locales` (`de`,
    /// `pt_BR`) alone, and lists the others as left out: the program says
    /// so when its UI language would use one. A locale ships its
    /// language's catalogue as well (`de_AT` ships `de`, which it falls
    /// back to), and a language its locales' (`de` ships `de_AT`). Case,
    /// and `-` against `_`, do not count. A catalogue that names no
    /// language is carried whatever its build ships. A build that does not
    /// shake carries every language, as a user's edit may switch to any.
    #[must_use]
    pub fn with_locales<S: Into<String>>(mut self, locales: impl IntoIterator<Item = S>) -> Self {
        self.locales
            .get_or_insert_with(BTreeSet::new)
            .extend(locales.into_iter().map(Into::into));
        self
    }

    /// A build that shakes cuts each font it carries that `pattern` names
    /// (`fonts/icons.ttf`, `fonts/*.ttf`; `*` stands for any run of
    /// characters) down to the glyphs of the characters its QML, its
    /// scripts and its catalogues write out, with printable ASCII and the
    /// no-break space, which formatted numbers and dates are made of. The
    /// glyph ids stay, so the font's other tables are kept as they are; a
    /// character left out falls back to another face. Meant for an icon
    /// font, of which a program shows a few glyphs: text a user types,
    /// or text read while the program runs (a file, the network), may be
    /// in characters the build never saw. A font whose glyphs may be drawn
    /// other than by their characters (substitution, colour layers,
    /// variations), one whose outlines are not TrueType, and every one when
    /// the program makes a character from its number
    /// (`String.fromCodePoint`), is kept whole, and [`fonts`](Self::fonts)
    /// says why.
    #[must_use]
    pub fn subsetting_font(mut self, pattern: impl Into<String>) -> Self {
        self.subset.push(pattern.into());
        self
    }

    /// Whether a pack, `shaken` or not, drops the files' descriptions.
    fn strips_docs(&self, shaken: bool) -> bool {
        !self.sources && self.strip_docs.unwrap_or(shaken)
    }

    /// The dependencies of the runtime a program built from `reach` needs
    /// (docs/research/14-tree-shaking.md §5): what the QML reaches needs,
    /// and what the types the build keeps besides need, those of every
    /// module reached when it keeps whole modules. A build that does not
    /// shake needs every one: what its program may load is not read.
    pub fn needs(&self, reach: &Reach) -> BTreeSet<Need> {
        self.needs_as(reach, self.shake())
    }

    /// [`needs`](Self::needs) for a build that shakes as `shake`.
    fn needs_as(&self, reach: &Reach, shake: Shake) -> BTreeSet<Need> {
        if shake == Shake::None {
            return Need::ALL.into_iter().collect();
        }
        let mut needs = reach.needs.clone();
        for &(module, name, type_needs) in reach::TYPE_NEEDS {
            let whole = shake == Shake::Modules && reach.modules.contains_key(module);
            let named = format!("{module}.{name}");
            if whole
                || self
                    .keep
                    .iter()
                    .any(|pattern| reach::matches(pattern, &named))
            {
                needs.extend(type_needs);
            }
        }
        // A picture a keep pattern names is shown by an address the QML
        // computes, and read by its format's reader.
        for pattern in &self.keep {
            needs.extend(reach::picture_needs(pattern));
        }
        // A font a keep pattern names is carried whatever names it, and
        // one packed as WOFF is read only with its reader.
        if self.keep.iter().any(|pattern| reach::is_woff_file(pattern)) {
            needs.insert(Need::Woff);
        }
        needs
    }

    /// The QML is also compiled against `crates`, which the program does
    /// not register: a program on the shared runtime loads each as a
    /// module library of its set the first time a file imports it, so
    /// `modules.rs` names none of them and the program links none.
    #[must_use]
    pub fn loading(mut self, crates: &[Crate]) -> Self {
        self.loaded.extend_from_slice(crates);
        self
    }

    /// Every crate the QML is compiled against.
    fn compiled_against(&self) -> Vec<Crate> {
        self.crates.iter().chain(&self.loaded).copied().collect()
    }

    /// How this build shakes: not at all when the pack carries its sources.
    pub fn shake(&self) -> Shake {
        if self.sources {
            Shake::None
        } else {
            self.shake
        }
    }

    /// `source`, compiled from `dirs`, as a pack: what the module's
    /// functions write, for a build that compiled it some other way.
    /// The pack carries the files under `dirs` of the kinds this build
    /// takes ([`with_files`](Self::with_files)), each by its path from its
    /// directory's root as the QML is keyed (the first directory's file of
    /// a path wins), and those a module's build keeps inside the program
    /// (`RESOURCES`) of whatever kind; a file of a module is also at its
    /// `qrc:` address, which loads that file even where an earlier
    /// directory's file holds its path. Where two files have one address,
    /// it is the one a build lists, then the one of the module with the
    /// longest address, then the first directory's. The program's own
    /// `qtquickcontrols2.conf` ([`ljos_compiler::app_conf`]) is also at
    /// [`ljos_controls::BUILT_CONF`], where its controls read it as it
    /// starts. Prints nothing for Cargo.
    pub fn pack(&self, source: &MapSource, dirs: &[&Path]) -> Result<Vec<u8>, BuildError> {
        self.pack_with(source, dirs, None, false)
    }

    /// [`pack`](Self::pack), leaving out of the files it carries those
    /// nothing `reach` reaches names, when there is a `reach`, and the
    /// descriptions when this build drops them from a pack `shaken` or not.
    fn pack_with(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        reach: Option<&Reach>,
        shaken: bool,
    ) -> Result<Vec<u8>, BuildError> {
        use ljos_engine::ComponentSource as _;

        let trailer = if self.sources {
            sources_of(dirs, self.controls_style(dirs)).encode(true)
        } else {
            Vec::new()
        };
        let mut source = source.clone();
        self.carry(&mut source, dirs, reach)?;
        // A pack with its sources is never shaken: what its users write
        // may show any text in any language.
        let shaking = shaken && !self.sources;
        let (_, characters) = catalogs::carry(
            &mut source,
            dirs,
            &catalogs::Shaking {
                reach: reach.filter(|_| shaking),
                locales: self.locales.as_ref().filter(|_| shaking),
            },
        )?;
        if let (true, Some(reach)) = (shaking, reach) {
            fonts::subset(&mut source, &self.subset, reach, characters);
        }
        if self.strips_docs(shaken) {
            let described: Vec<String> = source
                .keys()
                .filter(|key| source.load(key).is_some_and(|file| !file.docs.is_empty()))
                .map(str::to_owned)
                .collect();
            for key in described {
                let Some(file) = source.load(&key) else {
                    continue;
                };
                let mut file = (*file).clone();
                file.strip_docs();
                // Its bytecode, if any, goes with the file it was made for.
                source.remove(&key);
                source.insert(key, file);
            }
        }
        source
            .to_pack_with_trailer(&trailer)
            .map_err(BuildError::Pack)
    }

    /// [`pack`](Self::pack), leaving out the component files `reach` does
    /// not reach from the root: each is in the pack as a failure that
    /// says so, so that a value computed while the program runs that names
    /// it is told it was left out, not that it is not there. Kept all the
    /// same are the files a keep pattern names ([`keeping`](Self::keeping)),
    /// tests (`tst_*`) and the files the compiler writes for a module.
    ///
    /// It leaves out as well the files it would carry (pictures, fonts,
    /// models, a module's `RESOURCES`) that nothing reached names
    /// ([`carried_files`](Self::carried_files) says which): the pack lists
    /// them, and the program that runs it says a picture of them it is
    /// asked for was left out. A file is named by a url written in the QML
    /// or a script reached (`source: "img/sun.png"`, `Qt.resolvedUrl`, a
    /// url made from `import.meta.url`), which names the file beside the
    /// one that wrote it, by any string written in them that ends a file's
    /// path (`icons/sun.png` in a list or a script's variable), by a file
    /// kept that names it (a model's buffers and textures), or by a keep
    /// pattern; a picture also by its name without its suffix or at a
    /// scale (`sun@2x.png`). A path computed while the program runs keeps
    /// what the parts of it written out bound (`"img/" + name + ".png"`
    /// keeps `img/*.png`); one with nothing written out names nothing. A
    /// module's `RESOURCES` file of a kind the build does not take (a
    /// `.conf`) is kept whatever names it.
    ///
    /// Of the files it keeps, it leaves out what nothing reached uses
    /// ([`dead_code`](Self::dead_code) says what): the inline components
    /// nothing reaches, each still in its file by its name with nothing in
    /// it, and of a TypeScript module the exports nothing reads, with the
    /// functions only they name. A module nothing reads anything of is
    /// not run (docs/DIALECT.md §4.4). Kept whole are the files a keep
    /// pattern names, tests and the files the compiler writes, and the
    /// modules any of them imports. An inline component left out is made
    /// empty, with no message, if something the reach did not see makes
    /// it: unlike a file left out, it does not say it was. And it drops
    /// the files' descriptions unless told
    /// [`keeping_docs`](Self::keeping_docs).
    ///
    /// With no root every file is one, and none is left out; nor is
    /// anything from a pack that carries its sources
    /// ([`with_sources`](Self::with_sources)), or by a build that does not
    /// shake ([`Shake::None`], the default), as
    /// [`dead_code`](Self::dead_code) and
    /// [`carried_files`](Self::carried_files) say of it. A build that does
    /// not shake packs what [`pack`](Self::pack) does, its descriptions
    /// with it unless told [`stripping_docs`](Self::stripping_docs).
    ///
    /// A `reach` that makes what only a GPU draws is refused by a build
    /// [`without_gpu`](Self::without_gpu).
    pub fn pack_reached(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        reach: &Reach,
    ) -> Result<Vec<u8>, BuildError> {
        self.drawn_without_gpu(reach)?;
        self.pack_shaken(source, dirs, reach).map(|(pack, _)| pack)
    }

    /// Refuses what only a GPU draws in a program built without a painter
    /// for one.
    fn drawn_without_gpu(&self, reach: &Reach) -> Result<(), BuildError> {
        let gpu = Gpu::of(reach);
        if self.gpu || gpu.places().is_empty() {
            Ok(())
        } else {
            Err(BuildError::NeedsGpu(gpu))
        }
    }

    /// [`pack_reached`](Self::pack_reached), with what it dropped.
    fn pack_shaken(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        reach: &Reach,
    ) -> Result<(Vec<u8>, DeadCode), BuildError> {
        use ljos_engine::ComponentSource as _;

        // A pack that carries its sources is a program's that links the
        // compiler, whose users may give it QML that names any file, type,
        // component or export (ARCHITECTURE.md goal 1): it is never shaken.
        if self.sources {
            return Ok((self.pack(source, dirs)?, DeadCode::Kept));
        }
        // A build that does not shake packs what `write_pack` packs for it,
        // descriptions and all unless told to drop them.
        if self.shake() == Shake::None {
            return Ok((self.pack(source, dirs)?, DeadCode::Kept));
        }
        if reach.root.is_none() {
            return Ok((self.pack_with(source, dirs, None, true)?, DeadCode::Kept));
        }
        // Not `reach.unreached`: that leaves out what a computed address
        // may name, which a build that shakes leaves out unless it is kept.
        let left_out: Vec<_> = source
            .keys()
            .filter_map(|key| {
                let file = source.load(key)?;
                let name = file.dialect.file_name(key);
                let kept = reach.files.contains(&name) || self.kept_whole(key, &name);
                (!kept).then(|| (key.to_owned(), file.dialect))
            })
            .collect();
        let mut source = source.clone();
        for (key, dialect) in left_out {
            source.remove(&key);
            source.insert_failure_as(key, dialect, ljos_engine::LEFT_OUT);
        }
        let dead = self.shake_code(&mut source, reach);
        Ok((self.pack_with(&source, dirs, Some(reach), true)?, dead))
    }

    /// Whether a build that shakes keeps the file `key` (`name` with its
    /// extension) and all of it whatever reaches it: a test, a file the
    /// compiler writes for a module, a file a keep pattern names.
    fn kept_whole(&self, key: &str, name: &str) -> bool {
        let base = name.rsplit('/').next().unwrap_or(name);
        base.starts_with("tst_")
            || ljos_compiler::is_generated(key)
            || self.keep.iter().any(|keep| reach::matches(keep, name))
    }

    /// What a pack built for `reach` leaves out of the files it carries:
    /// nothing when the build does not shake or `reach` has no root, else
    /// what [`pack_reached`](Self::pack_reached) drops. What a build's
    /// report prints.
    pub fn dead_code(&self, source: &MapSource, reach: &Reach) -> DeadCode {
        if self.shake() == Shake::None || reach.root.is_none() {
            return DeadCode::Kept;
        }
        let mut source = source.clone();
        self.shake_code(&mut source, reach)
    }

    /// Leaves out of the files of `source` that `reach` reaches what
    /// nothing reached uses ([`pack_reached`](Self::pack_reached)), and
    /// says what.
    fn shake_code(&self, source: &mut MapSource, reach: &Reach) -> DeadCode {
        use ljos_compiler::prune::{self, Pruned};
        use ljos_engine::ComponentSource as _;

        let keys: Vec<String> = source.keys().map(str::to_owned).collect();
        let mut shaken = Vec::new();
        // Of the modules, those a file kept whole imports: anything in
        // them may be read, which the pass did not follow.
        let mut whole = BTreeSet::new();
        for key in keys {
            let Some(file) = source.load(&key) else {
                continue;
            };
            let name = file.dialect.file_name(&key);
            if self.kept_whole(&key, &name) {
                whole.extend(file.scripts.iter().map(|script| script.key.clone()));
            } else if reach.files.contains(&name) {
                shaken.push((key, name));
            }
        }
        let mut components: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut exports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut skipped = BTreeSet::new();
        for (key, name) in shaken {
            let Some(file) = source.load(&key) else {
                continue;
            };
            let mut file = (*file).clone();
            let unreached: BTreeSet<String> = reach
                .inline
                .get(&name)
                .into_iter()
                .flatten()
                .filter(|inline| !inline.reached)
                .map(|inline| inline.name.clone())
                .collect();
            let hollowed = prune::hollow_components(&mut file, &unreached);
            let mut changed = !hollowed.is_empty();
            if changed {
                components.entry(name).or_default().extend(hollowed);
            }
            for script in &mut file.scripts {
                // A module the pass did not record is one it could not
                // follow: everything in it may be read.
                let Some(read) = reach.scripts.get(&script.key) else {
                    continue;
                };
                if whole.contains(&script.key) {
                    continue;
                }
                match prune::prune_module(script, read) {
                    Some(Pruned::Skipped) => {
                        skipped.insert(script.key.clone());
                    }
                    Some(Pruned::Exports(names)) => {
                        exports.entry(script.key.clone()).or_default().extend(names);
                    }
                    _ => continue,
                }
                changed = true;
            }
            if changed {
                // Its bytecode, if any, goes with the file it was made for.
                source.remove(&key);
                source.insert(key, file);
            }
        }
        DeadCode::Dropped {
            components,
            exports,
            skipped,
        }
    }

    /// What a pack built from `dirs` for `reach` carries of the files
    /// under them: every one when the build does not shake or `reach` has
    /// no root, else those [`pack_reached`](Self::pack_reached) keeps, with
    /// those it leaves out. What a build's report prints.
    pub fn carried_files(&self, dirs: &[&Path], reach: &Reach) -> Result<CarriedFiles, BuildError> {
        if self.shake() == Shake::None || reach.root.is_none() {
            return Ok(CarriedFiles::Every);
        }
        let Gathered { carried, addresses } = self.gather(dirs)?;
        let left_out = self.left_out(&carried, &addresses, reach);
        let carried = carried
            .into_keys()
            .filter(|key| !left_out.contains(key))
            .collect();
        Ok(CarriedFiles::Reached { carried, left_out })
    }

    /// What a pack built from `dirs` for `reach` carries of the catalogues
    /// in their `i18n` directories: every message of every language when
    /// the build does not shake, else the messages `reach` reaches (every
    /// one when it translates a text it cannot name, or has no root), of
    /// the languages [`with_locales`](Self::with_locales) names. What a
    /// build's report prints.
    pub fn catalogues(&self, dirs: &[&Path], reach: &Reach) -> Result<Catalogues, BuildError> {
        let shaking = self.shake() != Shake::None;
        let shaking = catalogs::Shaking {
            reach: (shaking && reach.root.is_some()).then_some(reach),
            locales: self.locales.as_ref().filter(|_| shaking),
        };
        let mut scratch = MapSource::new();
        catalogs::carry(&mut scratch, dirs, &shaking).map(|(catalogues, _)| catalogues)
    }

    /// What a pack built from `dirs` for `reach` does to the fonts
    /// [`subsetting_font`](Self::subsetting_font) names: nothing when the
    /// build does not shake or `reach` has no root, else what
    /// [`pack_reached`](Self::pack_reached) cuts, and what it keeps whole
    /// and why. What a build's report prints.
    pub fn fonts(&self, dirs: &[&Path], reach: &Reach) -> Result<Fonts, BuildError> {
        if self.shake() == Shake::None || reach.root.is_none() || self.subset.is_empty() {
            return Ok(Fonts::default());
        }
        let mut scratch = MapSource::new();
        self.carry(&mut scratch, dirs, Some(reach))?;
        let shaking = catalogs::Shaking {
            reach: Some(reach),
            locales: self.locales.as_ref(),
        };
        let (_, characters) = catalogs::carry(&mut scratch, dirs, &shaking)?;
        Ok(fonts::subset(&mut scratch, &self.subset, reach, characters))
    }

    /// Every character a program built from `dirs` for `reach` may draw,
    /// as a font cut to it keeps them: those `reach` writes out, those of
    /// the catalogues the pack carries, and those every program formats
    /// and elides with while it runs. What a bake of glyphs for a device
    /// without a shaper holds (`ljos glyphs`).
    pub fn kept_characters(
        &self,
        dirs: &[&Path],
        reach: &Reach,
    ) -> Result<BTreeSet<char>, BuildError> {
        // As the pack carries them: a build that does not shake keeps every
        // message of every language.
        let shaking = self.shake() != Shake::None;
        let shaking = catalogs::Shaking {
            reach: (shaking && reach.root.is_some()).then_some(reach),
            locales: self.locales.as_ref().filter(|_| shaking),
        };
        let mut scratch = MapSource::new();
        let (_, characters) = catalogs::carry(&mut scratch, dirs, &shaking)?;
        Ok(fonts::kept_characters(reach, characters))
    }

    /// Puts the files under `dirs` this build carries into `source`: of
    /// them, those `reach` names when there is a `reach`, the others
    /// listed as left out.
    fn carry(
        &self,
        source: &mut MapSource,
        dirs: &[&Path],
        reach: Option<&Reach>,
    ) -> Result<(), BuildError> {
        let unread = |path: &Path| {
            let path = path.to_path_buf();
            move |source| BuildError::Read { path, source }
        };
        let Gathered { carried, addresses } = self.gather(dirs)?;
        let left_out = match reach {
            Some(reach) => self.left_out(&carried, &addresses, reach),
            None => BTreeSet::new(),
        };
        // Each shader source carried with the program it compiles to, by
        // the key of the source: the one the project carries beside it
        // (`ljos shaders` made it), else the one this build makes.
        let mut precompiled = BTreeMap::new();
        for (key, (path, _)) in &carried {
            if left_out.contains(key) {
                source.insert_left_out_file(key.clone());
                continue;
            }
            let bytes = std::fs::read(path).map_err(unread(path))?;
            if is_shader_source(key) {
                let artifact_key = format!("{key}.{}", ljos_shader::ARTIFACT_SUFFIX);
                if carried.contains_key(&artifact_key) {
                    // The project's own, which the loop carries as it is:
                    // it answers at the source's address as one this
                    // build makes does.
                    if !left_out.contains(&artifact_key) {
                        precompiled.insert(key.clone(), artifact_key);
                    }
                } else if let Some(artifact) = precompiled_shader(key, &bytes) {
                    source.insert_resource(artifact_key.clone(), artifact.into_bytes());
                    precompiled.insert(key.clone(), artifact_key);
                }
            }
            source.insert_resource(key.clone(), bytes);
        }
        for (address, key) in addresses {
            // The program is told a file it asks for by its address was
            // left out, as it is one it asks for by its path.
            if left_out.contains(&key) {
                source.insert_left_out_file(address);
            } else {
                if let Some(artifact_key) = precompiled.get(&key) {
                    let artifact = format!("{address}.{}", ljos_shader::ARTIFACT_SUFFIX);
                    source.insert_resource_address(artifact, artifact_key.clone());
                }
                source.insert_resource_address(address, key);
            }
        }
        // The program's own `qtquickcontrols2.conf`, the one its style was
        // compiled for ([`controls_style`](Self::controls_style)), where a
        // Qt build compiles it in: its controls read each style's settings
        // from it as the program starts (`ljos::App`), unless
        // `QT_QUICK_CONTROLS_CONF` names another file then. A build that
        // shakes carries it too, as no QML names it.
        if let Some(path) = ljos_compiler::app_conf(dirs, &self.root) {
            let bytes = std::fs::read(&path).map_err(unread(&path))?;
            source.insert_resource(ljos_controls::BUILT_CONF, bytes);
        }
        Ok(())
    }

    /// Of `carried`, what a build that shakes leaves out for `reach`
    /// ([`assets::left_out`]).
    fn left_out(
        &self,
        carried: &BTreeMap<String, (PathBuf, bool)>,
        addresses: &BTreeMap<String, String>,
        reach: &Reach,
    ) -> BTreeSet<String> {
        let may: BTreeMap<String, bool> = carried
            .iter()
            .map(|(key, (_, may))| (key.clone(), *may))
            .collect();
        // A file that cannot be read names nothing here; carrying it
        // fails the build with why.
        let read = |key: &str| {
            carried
                .get(key)
                .and_then(|(path, _)| std::fs::read(path).ok())
        };
        assets::left_out(&may, addresses, reach, &self.keep, &read)
    }

    /// The files under `dirs` this build carries, before a build that
    /// shakes leaves any out, with the `qrc:` addresses that name them.
    fn gather(&self, dirs: &[&Path]) -> Result<Gathered, BuildError> {
        let unread = |path: &Path| {
            let path = path.to_path_buf();
            move |source| BuildError::Read { path, source }
        };
        // By path from its root, where each file is and which of `dirs` it
        // was found under: the first directory's file of a path wins.
        let mut carried: BTreeMap<String, (PathBuf, usize)> = BTreeMap::new();
        // Each `qrc:` address and the file it names, of those an import
        // sees, ranked as `Platform::mounted_file` ranks them: one a build
        // lists, then the longest module address, then the first directory's.
        let mut claims: BTreeMap<String, Claim> = BTreeMap::new();
        let kept = ljos_compiler::root_files(dirs)
            .map_err(|(path, source)| BuildError::Read { path, source })?;
        for (at, (&dir, kept)) in dirs.iter().zip(kept).enumerate() {
            let root = std::fs::canonicalize(dir).map_err(unread(dir))?;
            // A file is the project's only where it really is under its
            // root: a link that leads out of it (`pics/dot.png` to a
            // private file elsewhere) would ship a file nobody chose.
            let key = |path: &Path| {
                let real = std::fs::canonicalize(path).ok()?;
                let under = real.strip_prefix(&root).ok()?;
                let mut relative = std::path::PathBuf::new();
                let mut climbs = false;
                for part in path.strip_prefix(dir).ok()?.components() {
                    match part {
                        std::path::Component::Normal(name) => relative.push(name),
                        std::path::Component::CurDir => {}
                        // A build may list a file above its own directory
                        // (`../images/a.csv`), though none above the root.
                        std::path::Component::ParentDir if relative.pop() => climbs = true,
                        _ => return None,
                    }
                }
                // After a link, `..` climbs from where the link leads.
                if climbs && std::fs::canonicalize(dir.join(&relative)).ok().as_ref() != Some(&real)
                {
                    relative = under.to_owned();
                }
                let parts: Option<Vec<&str>> = relative.iter().map(|p| p.to_str()).collect();
                Some(parts?.join("/"))
            };
            let mut mine = BTreeMap::new();
            let mut files = Vec::new();
            ljos_compiler::files_below_naming(dir, |_| true, &mut files)
                .map_err(|(path, source)| BuildError::Read { path, source })?;
            for path in files {
                let wanted = path
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| self.files.iter().any(|kind| x.eq_ignore_ascii_case(kind)));
                let hidden = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_none_or(|n| n.starts_with('.'));
                if let (true, false, Some(key)) = (wanted, hidden, key(&path)) {
                    mine.insert(key, path);
                }
            }
            // Kept in the program by its build, whatever its kind.
            for path in kept.kept {
                if let Some(key) = key(&path) {
                    mine.insert(key, path);
                }
            }
            for (file, path) in &mine {
                carried
                    .entry(file.clone())
                    .or_insert_with(|| (path.clone(), at));
            }
            let mut claim = |address: String, rank: usize, file: String| {
                if claims.get(&address).is_some_and(|held| held.rank >= rank) {
                    return;
                }
                let path = mine[&file].clone();
                let claim = Claim {
                    rank,
                    at,
                    file,
                    path,
                };
                claims.insert(address, claim);
            };
            for (address, path) in &kept.resources {
                if let Some(key) = key(path) {
                    claim(address.clone(), usize::MAX, key);
                }
            }
            // A module's address names the files of its own directory.
            for (prefix, module) in &kept.resource_dirs {
                let Some(under) = key(module) else {
                    continue;
                };
                let under = if under.is_empty() {
                    under
                } else {
                    format!("{under}/")
                };
                for file in mine.keys() {
                    if let Some(rest) = file.strip_prefix(&under) {
                        claim(format!("{prefix}/{rest}"), prefix.len(), file.clone());
                    }
                }
            }
        }
        let mut addresses: BTreeMap<String, String> = BTreeMap::new();
        // Where an earlier directory's file holds its path, a file is
        // carried under the first address that names it.
        let mut shadowed: BTreeMap<(usize, String), String> = BTreeMap::new();
        for (address, Claim { at, file, path, .. }) in claims {
            let carried_as = if carried[&file].1 == at {
                file
            } else if let Some(first) = shadowed.get(&(at, file.clone())) {
                first.clone()
            } else {
                carried.insert(address.clone(), (path, at));
                shadowed.insert((at, file), address.clone());
                address.clone()
            };
            addresses.insert(address, carried_as);
        }
        // A build that shakes may leave out a file of the kinds it takes,
        // those QML loads: one a module's build lists of another kind (a
        // `.conf`) is read by what the pass does not read, and one carried
        // under its address in place of an earlier directory's file of its
        // path is loaded by an address that file may share.
        let carried = carried
            .into_iter()
            .map(|(key, (path, _))| {
                let file = key.rsplit('/').next().unwrap_or_default();
                let may = !key.starts_with("qrc:")
                    && file.rsplit_once('.').is_some_and(|(_, extension)| {
                        self.files
                            .iter()
                            .any(|kind| extension.eq_ignore_ascii_case(kind))
                    });
                (key, (path, may))
            })
            .collect();
        Ok(Gathered { carried, addresses })
    }

    /// See [`compile_dirs`].
    pub fn compile_dirs(
        &self,
        dirs: &[&Path],
        register: impl Fn(&Engine),
        out: &Path,
    ) -> Result<(), BuildError> {
        self.watch(dirs);
        let (source, oracle, engine) = registered_source(
            dirs,
            &self.compiled_against(),
            register,
            self.controls_style(dirs),
        )?;
        self.write_pack(&source, dirs, &engine, &oracle, out, OwnRust::Beside)
            .map(drop)
    }

    /// See [`compile_dirs_to_rust`].
    pub fn compile_dirs_to_rust(
        &self,
        dirs: &[&Path],
        register: impl Fn(&Engine),
        out: &Path,
    ) -> Result<Vec<CompiledFile>, BuildError> {
        self.watch(dirs);
        let (source, oracle, engine) = registered_source(
            dirs,
            &self.compiled_against(),
            register,
            self.controls_style(dirs),
        )?;
        let (pack, dead) = self.write_pack(&source, dirs, &engine, &oracle, out, OwnRust::Apart)?;
        write_rust(&pack, &dead, &oracle, &out.with_extension("rs"))
    }

    /// See [`compile_dirs_with_types`].
    pub fn compile_dirs_with_types(
        &self,
        dirs: &[&Path],
        types: &Path,
        out: &Path,
    ) -> Result<(), BuildError> {
        self.watch(dirs);
        let (source, oracle, engine) = typed_source(
            dirs,
            types,
            &self.compiled_against(),
            self.controls_style(dirs),
        )?;
        self.write_pack(&source, dirs, &engine, &oracle, out, OwnRust::Beside)
            .map(drop)
    }

    /// See [`compile_dirs_with_types_to_rust`].
    pub fn compile_dirs_with_types_to_rust(
        &self,
        dirs: &[&Path],
        types: &Path,
        out: &Path,
    ) -> Result<Vec<CompiledFile>, BuildError> {
        self.watch(dirs);
        let (source, oracle, engine) = typed_source(
            dirs,
            types,
            &self.compiled_against(),
            self.controls_style(dirs),
        )?;
        let (pack, dead) = self.write_pack(&source, dirs, &engine, &oracle, out, OwnRust::Apart)?;
        write_rust(&pack, &dead, &oracle, &out.with_extension("rs"))
    }

    /// Writes the pack `out`, its reach ([`reach_path`]) and its
    /// registration ([`modules_path`]), and hands back the pack's files
    /// with what it dropped of them. `engine` has every module the QML
    /// was compiled against. For a program without the JS engine that
    /// shakes, the registration holds the Rust of what only the engine
    /// would run: of the toolkit's files, and of the pack's as `own` says.
    fn write_pack(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        engine: &Engine,
        oracle: &EngineOracle,
        out: &Path,
        own: OwnRust,
    ) -> Result<(MapSource, DeadCode), BuildError> {
        let oracle = AnyOracle::from(oracle);
        let reach = self.reach(source, dirs, &oracle);
        self.drawn_without_gpu(&reach)?;
        if !self.gpu
            && let Some(windows) = SeeThrough::of(&reach)
        {
            println!(
                "cargo:warning={windows}, which this build has no GPU painter for: the processor draws it over black"
            );
        }
        let shake = self.shake();
        let (pack, dead) = if shake == Shake::None {
            // Not an error: a small build that does not shake may leave them
            // out on purpose. But nothing else would say that what it loads
            // at run time may need them.
            if let Some(linked) = &self.linked {
                let missing: Vec<&str> = Need::ALL
                    .into_iter()
                    .filter(|need| !linked.contains(need))
                    .map(Need::feature)
                    .collect();
                if !missing.is_empty() {
                    println!(
                        "cargo:warning=a build that does not shake may load anything, and this one is built without {} (turn on `standard`, or the features)",
                        missing.join(", ")
                    );
                }
            }
            (self.pack(source, dirs)?, DeadCode::Kept)
        } else {
            let names: Vec<String> = reach
                .unresolved
                .iter()
                .flat_map(|(file, names)| names.iter().map(move |name| format!("{file}: {name}")))
                .collect();
            if !names.is_empty() {
                return Err(BuildError::Unresolved { names });
            }
            if let Some(linked) = &self.linked {
                let needs: Vec<String> = self
                    .needs(&reach)
                    .difference(linked)
                    .map(|need| need.feature().to_owned())
                    .collect();
                if !needs.is_empty() {
                    return Err(BuildError::Needs { needs });
                }
            }
            self.pack_shaken(source, dirs, &reach)?
        };
        let packed = write_pack(&pack, out)?;
        let path = reach_path(out);
        let text = reach.to_json().map_err(|e| BuildError::Write {
            path: path.clone(),
            source: std::io::Error::other(e),
        })?;
        write_file(path, &text)?;
        let closure = self.closure(engine, &reach, &oracle);
        let packs = if shake != Shake::None && closure.registration.parts.contains(&shake::CONTROLS)
        {
            // The style is the one the compile chose: the build runs
            // again when what chose it changes.
            for var in STYLE_VARS {
                println!("cargo:rerun-if-env-changed={var}");
            }
            if let Some(conf) = std::env::var_os("QT_QUICK_CONTROLS_CONF") {
                println!("cargo:rerun-if-changed={}", Path::new(&conf).display());
            }
            // The program's own file is under `dirs`, which the build
            // already watches whole; one added later is found there too.
            let style = styles::style_of(&reach, self.controls_style(dirs));
            let carried = styles::with_carried(
                styles::styles_of(style.as_ref(), &self.styles),
                &closure.files,
            );
            Some(styles::write_packs(out, style, carried, &closure.files)?)
        } else {
            None
        };
        let installed = self.installed_from(engine, &reach, &closure);
        write_file(kept_path(out), installed.to_json())?;
        // A program with the engine has none: the engine runs all of it.
        let compiled = if self.js || shake == Shake::None {
            None
        } else {
            let own = match own {
                OwnRust::Beside => Some(&packed),
                OwnRust::Apart => None,
            };
            js_engine::rust_of(own, &reach, engine, &closure.files, &oracle)
        };
        let mut modules_rs =
            closure
                .registration
                .modules_rs_with(&self.crates, packs.as_ref(), compiled.as_deref());
        modules_rs.push_str(&kept_rs(&installed));
        write_file(modules_path(out), &modules_rs)?;
        Ok((packed, dead))
    }

    /// The QML under `dirs` compiled as this build compiles it, for its
    /// [`controls_style`](Self::controls_style), against the table of
    /// types alone: for a tool that reads what a build would reach
    /// without registering a program's native types. Each diagnostic is
    /// printed to stderr; an error fails the compile.
    pub fn compile_source(&self, dirs: &[&Path]) -> Result<MapSource, BuildError> {
        Ok(compile_styled_with_oracle(
            dirs,
            ljos_front::QtTypeOracle.into(),
            self.controls_style(dirs),
            OnError::Fail,
        )?)
    }

    /// [`compile_source`](Self::compile_source) against `engine` in place
    /// of the table: as the program's build and `ljos update` compile, a
    /// type the table knows staying the table's and the engine's natives
    /// filling the gaps. What a program keeps ([`installed`](Self::installed))
    /// is read from this compile, or it keys the toolkit's own types under
    /// other modules than the program's build does. Unlike a build
    /// script's compile, it says nothing to Cargo.
    pub fn compile_against(
        &self,
        dirs: &[&Path],
        engine: &Engine,
    ) -> Result<MapSource, BuildError> {
        Ok(compile_styled_with_oracle(
            dirs,
            EngineOracle::from_engine(engine).into(),
            self.controls_style(dirs),
            OnError::Fail,
        )?)
    }

    /// [`compile_against`](Self::compile_against), printing no
    /// diagnostic: for a tool that has printed them from
    /// [`compile_source`](Self::compile_source) already, and compiles
    /// again as the program's build does (to tell whether its program
    /// needs the JS engine, [`js_engine`](Self::js_engine)).
    pub fn compile_against_quietly(
        &self,
        dirs: &[&Path],
        engine: &Engine,
    ) -> Result<MapSource, BuildError> {
        Ok(compile_styled(
            dirs,
            EngineOracle::from_engine(engine).into(),
            self.controls_style(dirs),
            OnError::Fail,
            false,
        )?)
    }

    /// The style this build compiles the QML under `dirs` for, behind
    /// `import QtQuick.Controls`: this process's `QT_QUICK_CONTROLS_STYLE`,
    /// else the file its `QT_QUICK_CONTROLS_CONF` names, else the
    /// program's own `qtquickcontrols2.conf` beside its root file or at the
    /// top of a directory, which a Qt build compiles in, else the
    /// platform's ([`ljos_compiler::built_controls_style`]).
    pub fn controls_style(&self, dirs: &[&Path]) -> Option<ControlsStyle> {
        // The platform's own style when the program links it. "The
        // program" here is the build script's own `ljos`: a program that
        // turns on a platform style turns it on in its
        // `[build-dependencies]` `ljos` too, or the build carries Fusion
        // or Basic where an unshaken build would draw the platform's.
        ljos_compiler::add_linked_styles(ljos_styles::style_names());
        let conf = ljos_compiler::app_conf(dirs, &self.root);
        ljos_compiler::built_controls_style(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).ok(),
            conf.as_deref(),
        )
    }

    /// What a program built from `reach` keeps (docs/research/14-tree-shaking.md
    /// §7, S9): what its build writes beside the pack ([`kept_path`]) and
    /// into `modules.rs` as `KEPT`, which an update of its QML is checked
    /// against. `engine` has every module the QML was compiled against.
    pub fn installed(
        &self,
        engine: &Engine,
        reach: &Reach,
        oracle: impl Into<AnyOracle>,
    ) -> Installed {
        let closure = self.closure(engine, reach, &oracle.into());
        self.installed_from(engine, reach, &closure)
    }

    fn installed_from(
        &self,
        engine: &Engine,
        reach: &Reach,
        closure: &shake::Closure,
    ) -> Installed {
        let shake = self.shake();
        // Every module the program has a type of, kept or left out, and
        // what its own QML reached: a module none of them names is one it
        // was built without.
        let mut modules: BTreeSet<String> = engine
            .registered_types()
            .into_iter()
            .map(|ty| ty.module)
            .collect();
        modules.extend(reach.modules.keys().cloned());
        modules.extend(closure.registration.left_out.keys().cloned());
        let style_files = (shake != Shake::None).then(|| self.style_files(closure));
        // A program that did not shake links what its runtime has whole:
        // its users' edits may need any of it.
        let needs = self
            .linked
            .as_ref()
            .filter(|_| shake != Shake::None)
            .map(|linked| {
                let mut needs: BTreeSet<String> = linked
                    .iter()
                    .map(|need| need.feature().to_owned())
                    .collect();
                if self.js {
                    needs.insert(ljos_engine::update::JS.to_owned());
                }
                needs
            });
        Installed {
            shake: shake.name().to_owned(),
            sources: self.sources,
            root: self.root.clone(),
            keep: self.keep.clone(),
            keep_styles: self.styles.clone(),
            locales: self.locales.clone(),
            subset_fonts: self.subset.clone(),
            // Only a build that names its own kinds says so: the defaults
            // would cost every program's kept set the whole list.
            files: (!self.files.iter().eq(FILE_KINDS)).then(|| self.files.clone()),
            strip_docs: self.strip_docs,
            modules,
            left_out: closure.registration.left_out.clone(),
            style_files,
            needs,
            update_key: self.update_key.clone(),
            ..Installed::default()
        }
    }

    /// The style files a shaken build carries: those of its closure the
    /// style packs take, none when it keeps no control.
    fn style_files(&self, closure: &shake::Closure) -> BTreeSet<String> {
        if !closure.registration.parts.contains(&shake::CONTROLS) {
            return BTreeSet::new();
        }
        let keys: BTreeSet<String> = styles::keys().into_iter().collect();
        closure
            .files
            .iter()
            .filter(|file| keys.contains(*file))
            .cloned()
            .collect()
    }

    /// The options an update of the program `installed` describes is
    /// built with: its shake, root, keep patterns, styles, locales, fonts,
    /// kinds of files and descriptions, so that the update's pack is made as the
    /// program's was. The crates it registers whole are the caller's to
    /// add ([`registering`](Self::registering)), as the kept set names
    /// them by module alone. A shake this version does not know builds the
    /// update unshaken, which a shaken program refuses only where it lacks
    /// what the update reaches.
    #[must_use]
    pub fn for_installed(installed: &Installed) -> Self {
        let mut options = Options::new()
            .with_root(installed.root.clone())
            .with_shake(Shake::parse(&installed.shake).unwrap_or(Shake::None));
        options.sources = installed.sources;
        options.keep = installed.keep.clone();
        options.styles = installed.keep_styles.clone();
        options.locales = installed.locales.clone();
        options.subset = installed.subset_fonts.clone();
        if let Some(files) = &installed.files {
            options.files = files.clone();
        }
        options.strip_docs = installed.strip_docs;
        options.update_key = installed.update_key.clone();
        options.update_names_js = installed.records_js();
        options
    }

    /// `source`, compiled from `dirs` against `engine` (which `oracle`
    /// reads), as an update's pack: packed as this build packs, shaken
    /// when it shakes, with what it reaches of the program written into
    /// it ([`Wants`], at [`ljos_engine::update::WANTS`]), which the
    /// program checks before it runs it ([`App::update`](crate::App::update)).
    /// Fails as a build that shakes fails on names it cannot follow.
    pub fn update_pack(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        engine: &Engine,
        oracle: impl Into<AnyOracle>,
    ) -> Result<(Vec<u8>, Wants), BuildError> {
        self.update_pack_with(source, dirs, engine, &oracle.into())
    }

    fn update_pack_with(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        engine: &Engine,
        oracle: &AnyOracle,
    ) -> Result<(Vec<u8>, Wants), BuildError> {
        let reach = self.reach(source, dirs, oracle);
        let shake = self.shake();
        let pack = if shake == Shake::None {
            self.pack(source, dirs)?
        } else {
            let names: Vec<String> = reach
                .unresolved
                .iter()
                .flat_map(|(file, names)| names.iter().map(move |name| format!("{file}: {name}")))
                .collect();
            if !names.is_empty() {
                return Err(BuildError::Unresolved { names });
            }
            self.pack_shaken(source, dirs, &reach)?.0
        };
        let closure = self.closure(engine, &reach, oracle);
        let mut wants = Wants {
            sources: self.sources,
            types: reach.modules.clone(),
            style_files: self.style_files(&closure),
            // What a shaken program would have to link to run it; a
            // program that did not shake checks none.
            needs: self
                .needs_as(
                    &reach,
                    if shake == Shake::None {
                        Shake::Types
                    } else {
                        shake
                    },
                )
                .iter()
                .map(|need| need.feature().to_owned())
                .collect(),
            ..Wants::default()
        };
        // A program built without the JS engine refuses a file that needs
        // it when the file loads: the update says so up front, and where.
        // One that cannot tell (it does not shake, or has a worker) needs
        // it, with no place to name.
        let js = if self.update_names_js {
            self.js_engine_beside(source, engine, &reach, oracle, js_engine::Runs::Tiers)
        } else {
            JsEngine::Without
        };
        match js {
            JsEngine::Without => {}
            JsEngine::Needs(places) => {
                wants.needs.insert(ljos_engine::update::JS.to_owned());
                wants.js_places = places;
            }
            JsEngine::Keeps(_) => {
                wants.needs.insert(ljos_engine::update::JS.to_owned());
            }
        }
        // The pack read back, so that what it reaches goes in beside its
        // files and its sources stay after them.
        let mut packed = MapSource::from_pack(&pack).map_err(BuildError::Pack)?;
        wants.put(&mut packed);
        let trailer = packed.trailer().map(<[u8]>::to_vec).unwrap_or_default();
        let pack = packed
            .to_pack_with_trailer(&trailer)
            .map_err(BuildError::Pack)?;
        Ok((pack, wants))
    }

    /// Compiles every `.qml` file under `dirs`, against the standard
    /// modules, the crates this build registers and what `register`
    /// registers, into the update `out` for the program `installed`
    /// describes, built with [`for_installed`](Self::for_installed)'s
    /// options and these crates. Fails with what the program lacks when it
    /// would refuse the update, and writes nothing then: what `ljos update`
    /// says up front. So it does, before it compiles anything, when the
    /// program takes only updates signed with its key and this build signs
    /// with none or another ([`signing`](Self::signing)). Signs the update
    /// when it is given a key. Hands back what the update reaches.
    pub fn write_update(
        &self,
        dirs: &[&Path],
        register: impl Fn(&Engine),
        installed: &Installed,
        out: &Path,
    ) -> Result<Wants, BuildError> {
        use ljos_engine::update::signed;
        let public = self
            .signing
            .as_ref()
            .map(|seed| signed::to_hex(&signed::public_key(&seed.0)));
        if let Some(key) = &installed.update_key {
            match &public {
                None => return Err(BuildError::Unsigned { key: key.clone() }),
                Some(found) if found != key => {
                    return Err(BuildError::OtherKey {
                        found: found.clone(),
                        key: key.clone(),
                    });
                }
                Some(_) => {}
            }
        }
        self.watch(dirs);
        let (source, oracle, engine) =
            registered_source(dirs, &self.crates, register, self.controls_style(dirs))?;
        let (pack, wants) = self.update_pack(&source, dirs, &engine, &oracle)?;
        installed.takes(&wants)?;
        match &self.signing {
            Some(seed) => std::fs::write(out, signed::sign(&seed.0, &pack)).map_err(|source| {
                BuildError::Write {
                    path: out.to_path_buf(),
                    source,
                }
            })?,
            None => {
                write_pack(&pack, out)?;
            }
        }
        Ok(wants)
    }

    /// What this build keeps of the standard modules and of the style
    /// files for `reach`. A build that does not shake keeps every part
    /// and names no file: it registers the whole of each.
    fn closure(&self, engine: &Engine, reach: &Reach, oracle: &AnyOracle) -> shake::Closure {
        let shake = self.shake();
        // Only a build that shakes reads the style files: one that does
        // not keeps them all.
        let keys = if shake == Shake::None {
            Vec::new()
        } else {
            styles::keys()
        };
        shake::closure(
            engine,
            reach,
            shake,
            &self.keep,
            crate::registration::FOLLOWS,
            &keys,
            oracle,
        )
    }

    /// What this build carries of the controls' styles for `reach`, read
    /// from `dirs`: the style its QML was compiled for
    /// ([`controls_style`](Self::controls_style)) and the style files its
    /// QML reaches, or every style when it does not shake. What a build's
    /// report prints. `engine` has every module the QML was compiled
    /// against.
    pub fn carried(
        &self,
        dirs: &[&Path],
        engine: &Engine,
        reach: &Reach,
        oracle: impl Into<AnyOracle>,
    ) -> Carried {
        self.carried_with(dirs, engine, reach, &oracle.into())
    }

    fn carried_with(
        &self,
        dirs: &[&Path],
        engine: &Engine,
        reach: &Reach,
        oracle: &AnyOracle,
    ) -> Carried {
        if self.shake() == Shake::None {
            return Carried::Every;
        }
        let closure = self.closure(engine, reach, oracle);
        if !closure.registration.parts.contains(&shake::CONTROLS) {
            return Carried::Reached {
                style: None,
                styles: Vec::new(),
                files: Default::default(),
            };
        }
        let style = styles::style_of(reach, self.controls_style(dirs));
        let styles = styles::with_carried(
            styles::styles_of(style.as_ref(), &self.styles),
            &closure.files,
        );
        let keys: std::collections::BTreeSet<String> = styles::keys().into_iter().collect();
        let files = closure
            .files
            .into_iter()
            .filter(|file| keys.contains(file))
            .collect();
        Carried::Reached {
            style,
            styles,
            files,
        }
    }

    /// What this build registers of the standard modules for `reach`:
    /// what `modules.rs` names, for a build that compiled its QML some
    /// other way. `engine` has every module the QML was compiled against.
    pub fn registration(
        &self,
        engine: &Engine,
        reach: &Reach,
        oracle: impl Into<AnyOracle>,
    ) -> Registration {
        self.closure(engine, reach, &oracle.into()).registration
    }

    /// Why this build keeps each part of the standard modules that not
    /// every program has, for `reach`: what a build's report prints, so
    /// that a part kept for one type of it ([`Link::alone`]) is seen. None
    /// for a build that does not shake. `engine` has every module the QML
    /// was compiled against.
    pub fn links(&self, engine: &Engine, reach: &Reach, oracle: impl Into<AnyOracle>) -> Vec<Link> {
        self.closure(engine, reach, &oracle.into()).links
    }

    /// What `source`'s files, compiled from `dirs` against `oracle`,
    /// reach from the root ([`with_root`](Self::with_root)): what the
    /// module's functions write beside the pack ([`reach_path`]), for a
    /// build that compiled it some other way. A file a keep pattern names
    /// ([`keeping`](Self::keeping)) is a root as well: a build that keeps
    /// a page a computed address loads keeps what the page reaches too.
    pub fn reach(&self, source: &MapSource, dirs: &[&Path], oracle: impl Into<AnyOracle>) -> Reach {
        self.analyse(source, dirs, oracle).reach
    }

    /// The [`reach`](Self::reach), with what the pass found to tell the
    /// author on the way: a build that bakes glyphs says where a size it
    /// leaves out is written.
    pub fn analyse(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        oracle: impl Into<AnyOracle>,
    ) -> reach::Analysis {
        self.analyse_with(source, dirs, &oracle.into())
    }

    fn analyse_with(
        &self,
        source: &MapSource,
        dirs: &[&Path],
        oracle: &AnyOracle,
    ) -> reach::Analysis {
        use ljos_engine::ComponentSource as _;

        let compiled: Vec<_> = source
            .keys()
            .filter_map(|key| Some((key.to_owned(), source.load(key)?)))
            .collect();
        // The texts let the pass read a binding's script for the names it
        // reads of a module and the place of a computed address. Only the
        // text the file was compiled from: one edited since, or another
        // directory's copy of the path, may hold other scripts at the same
        // places, and the reach would follow what the pack does not run.
        // A file without its text is read from its compiled form alone.
        let texts: Vec<Option<String>> = compiled
            .iter()
            .map(|(key, file)| {
                let name = file.dialect.file_name(key);
                dirs.iter()
                    .filter_map(|dir| std::fs::read_to_string(dir.join(&name)).ok())
                    .find(|text| reach::compiled_from(file, text))
            })
            .collect();
        let files: Vec<ReachFile<'_>> = compiled
            .iter()
            .zip(&texts)
            .map(|((key, file), text)| ReachFile {
                key: key.as_str(),
                compiled: file,
                source: text.as_deref(),
            })
            .collect();
        let mut found = reach::analyse(&files, Some(self.root.as_str()), oracle);
        if found.reach.root.is_some() && !self.keep.is_empty() {
            // Each kept file's root is walked, even of a file the reach has:
            // reaching one of its inline components walks none of what its
            // root makes, which a computed address may load. What only that
            // root makes of another file's inline components is kept.
            // DECISION: a walk per kept file, as before; one already reached
            // costs a walk it did not before.
            let kept: Vec<&str> = compiled
                .iter()
                .filter(|(key, file)| {
                    let name = file.dialect.file_name(key);
                    *key != self.root && self.keep.iter().any(|keep| reach::matches(keep, &name))
                })
                .map(|(key, _)| key.as_str())
                .collect();
            for key in kept {
                let more = reach::analyse(&files, Some(key), oracle);
                merge(&mut found.reach, more.reach);
                // A file both walks reach is told of once.
                for finding in more.findings {
                    if !found.findings.contains(&finding) {
                        found.findings.push(finding);
                    }
                }
            }
        }
        self.carried_pictures(dirs, &mut found.reach);
        found
    }

    /// Adds to `found` the readers of the pictures the pack carries
    /// (docs/research/14-tree-shaking.md §5): a picture is read by its
    /// bytes, whatever names it, so a packed GIF a computed address may
    /// show needs the GIF reader though no QML says `.gif`. Each file is
    /// taken by its extension and by its first bytes, as the program
    /// tells a picture's format (a JPEG saved as `photo.png` is read as
    /// JPEG). A build that does not shake links every reader anyway, and
    /// carries every file, but the readers its pictures need are still
    /// told: an update it builds says so ([`Wants`]), and a program that
    /// links fewer refuses it rather than fail to show them. One whose
    /// files cannot be gathered fails as it packs, and needs every reader
    /// here.
    fn carried_pictures(&self, dirs: &[&Path], found: &mut Reach) {
        use std::io::Read as _;

        let Ok(Gathered { carried, addresses }) = self.gather(dirs) else {
            found.needs.extend(Need::PICTURES);
            return;
        };
        let left_out = if self.shake() != Shake::None && found.root.is_some() {
            self.left_out(&carried, &addresses, found)
        } else {
            BTreeSet::new()
        };
        let mut head = Vec::with_capacity(reach::PICTURE_HEAD);
        for (key, (path, _)) in &carried {
            if left_out.contains(key) {
                continue;
            }
            found.needs.extend(reach::picture_needs(key));
            head.clear();
            // One that cannot be read fails the pack with why.
            if let Ok(file) = std::fs::File::open(path) {
                let _ = file.take(reach::PICTURE_HEAD as u64).read_to_end(&mut head);
                found.needs.extend(reach::picture_bytes_needs(&head));
            }
        }
    }
}

/// Whether a carried file (`key`) is a shader source, by its extension: a
/// ShaderEffect's GLSL `.frag` or `.vert`, or a WGSL file.
fn is_shader_source(key: &str) -> bool {
    key.rsplit_once('.').is_some_and(|(_, extension)| {
        ["frag", "vert", "wgsl"]
            .iter()
            .any(|kind| extension.eq_ignore_ascii_case(kind))
    })
}

/// The program a carried shader source (`key`, `bytes`) compiles to, as a
/// `.ljsh` file's text (every stage of a WGSL file), for a source the
/// project carries no `.ljsh` of its own beside. A ShaderEffect or a
/// ShaderItem finds it as it finds one `ljos shaders` made, so a program
/// linked without the shader compiler (naga, `ljos_quick`'s
/// `shader-compile`, which a shipped program leaves off) shows its shaders
/// all the same. `None` for one that does not compile: a Quick3D
/// material's snippet is a `.frag` too, and its own compiler reads it when
/// it is shown; a shader given one that fails says why when it is shown in
/// a program that compiles.
fn precompiled_shader(key: &str, bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    ljos_shader::compile_file(&key.to_ascii_lowercase(), text)?
        .ok()
        .map(|stages| ljos_shader::write_artifact(&stages))
}

/// Where a build writes the reach of the pack `pack`: `reach.json` beside
/// a `qml.pack`, else `<pack's stem>.reach.json` beside it. A pack named
/// `reach.json` is never written over by its own reach, and two packs in
/// one directory keep a reach each.
pub fn reach_path(pack: &Path) -> PathBuf {
    if pack.file_name().is_some_and(|name| name == "qml.pack") {
        return pack.with_file_name(reach::FILE_NAME);
    }
    let mut name = pack.file_stem().unwrap_or_default().to_os_string();
    name.push(".reach.json");
    pack.with_file_name(name)
}

/// `into`, with what `from`, the reach of a kept file, reaches besides.
/// The root stays `into`'s; what either reaches is unreached no more.
fn merge(into: &mut Reach, from: Reach) {
    for (module, names) in from.modules {
        into.modules.entry(module).or_default().extend(names);
    }
    into.files.extend(from.files);
    // An inline component either reach reaches is reached: the pack
    // leaves out those neither does.
    for (file, inline) in from.inline {
        let have = into.inline.entry(file).or_default();
        for component in inline {
            match have.iter_mut().find(|had| had.name == component.name) {
                Some(had) => had.reached |= component.reached,
                None => have.push(component),
            }
        }
    }
    for (script, names) in from.scripts {
        into.scripts.entry(script).or_default().extend(names);
    }
    into.assets.extend(from.assets);
    into.named.extend(from.named);
    into.needs.extend(from.needs);
    into.gpu.extend(from.gpu);
    into.see_through.extend(from.see_through);
    for (context, texts) in from.strings {
        into.strings.entry(context).or_default().extend(texts);
    }
    into.translating.extend(from.translating);
    // Each character once, in code point order, as the pass writes them.
    let characters: BTreeSet<char> = into
        .characters
        .chars()
        .chain(from.characters.chars())
        .collect();
    into.characters = characters.into_iter().collect();
    into.text_styles.extend(from.text_styles);
    into.stood_in.extend(from.stood_in);
    for (file, names) in from.unresolved {
        into.unresolved.entry(file).or_default().extend(names);
    }
    for dynamic in from.dynamic {
        if !into.dynamic.contains(&dynamic) {
            into.dynamic.push(dynamic);
        }
    }
    // A format that may be Markdown is nothing to follow where another
    // file links the Markdown reader anyway, as the pass leaves it out
    // within one reach.
    if into.needs.contains(&Need::Markdown) {
        into.dynamic
            .retain(|dynamic| dynamic.kind != reach::DynamicKind::TextFormat);
    }
    into.dynamic.sort();
    let reached = &into.files;
    into.unreached.retain(|file| !reached.contains(file));
}

/// The texts of the files under `dirs` a user's file may be compiled
/// against, keyed from each directory's root as the compile keys them
/// (the first directory's file of a key wins, whichever extension it has:
/// [`ljos_ir::files::lay_over`]), with `style`, the one the
/// compile chose.
fn sources_of(dirs: &[&Path], style: Option<ControlsStyle>) -> PackSources {
    /// `unread` takes the files that are there and are not read: the
    /// compile follows no link, so the text of one is not carried.
    fn walk(
        root: &Path,
        dir: &Path,
        files: &mut BTreeMap<String, String>,
        unread: &mut Vec<String>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // `file_type` does not follow a link.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !ljos_compiler::skipped_dir(name) {
                    walk(root, &path, files, unread);
                }
                continue;
            }
            if name.starts_with('.') || !PackSources::carries(name) {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let key: Vec<&str> = relative.iter().filter_map(|p| p.to_str()).collect();
            if kind.is_symlink() {
                unread.push(key.join("/"));
                continue;
            }
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    files.insert(key.join("/"), text);
                }
                Err(_) => unread.push(key.join("/")),
            }
        }
    }
    let mut files = BTreeMap::new();
    for dir in dirs.iter().rev() {
        let mut over = BTreeMap::new();
        let mut unread = Vec::new();
        walk(dir, dir, &mut over, &mut unread);
        // The compile read no file in the place of one of these.
        for name in &unread {
            ljos_ir::files::give_way(&mut over, name);
        }
        ljos_ir::files::lay_over(&mut files, over);
    }
    PackSources { files, style }
}

fn typed_source(
    dirs: &[&Path],
    types: &Path,
    crates: &[Crate],
    style: Option<ControlsStyle>,
) -> Result<(MapSource, EngineOracle, Engine), BuildError> {
    println!("cargo:rerun-if-changed={}", types.display());
    println!("cargo:rerun-if-env-changed={}", crate::types::WRITE_VAR);
    let writing = crate::types::writing();
    let path = || types.to_path_buf();
    let read = std::fs::read_to_string(types)
        .map_err(|source| BuildError::TypesUnread {
            path: path(),
            source,
        })
        .and_then(|text| {
            TypeDump::from_json(&text).map_err(|source| BuildError::TypesUnreadable {
                path: path(),
                source,
            })
        });
    let dump = match read {
        Ok(dump) => dump,
        Err(_) if writing => TypeDump {
            format: TypeDump::FORMAT,
            modules: Vec::new(),
            unnamed: Vec::new(),
        },
        Err(e) => return Err(e),
    };
    let engine = crate::engine();
    for krate in crates {
        (krate.register)(&engine);
    }
    let oracle =
        EngineOracle::from_dump(&dump, &engine).map_err(|source| BuildError::NativeTypes {
            path: path(),
            source,
        })?;
    let source =
        match compile_styled_with_oracle(dirs, (&oracle).into(), style.clone(), OnError::Fail) {
            Ok(source) => source,
            Err(e) if writing => {
                for line in e.to_string().lines() {
                    println!("cargo:warning={line}");
                }
                println!(
                    "cargo:warning=packed as failing while {} is written; build again once it is",
                    types.display()
                );
                compile_styled_with_oracle(dirs, (&oracle).into(), style, OnError::Record)?
            }
            Err(source) => {
                return Err(BuildError::AgainstTypes {
                    path: path(),
                    source,
                });
            }
        };
    Ok((source, oracle, engine))
}

/// The registration a build writes beside a `qml.pack`
/// ([`Registration::modules_rs`], [`modules_path`]).
pub const MODULES_FILE: &str = "modules.rs";

/// What chooses the style the controls are drawn in as the QML is
/// compiled ([`Options::controls_style`]), besides the program's own
/// file under its directories, which the build watches with them.
const STYLE_VARS: &[&str] = &[
    "QT_QUICK_CONTROLS_STYLE",
    "QT_QUICK_CONTROLS_CONF",
    "QT_QUICK_CONTROLS_FALLBACK_STYLE",
];

/// Where a build writes the registration of the pack `pack`, named as
/// its reach is ([`reach_path`]): `modules.rs` beside a `qml.pack`, else
/// `<pack's stem>.modules.rs` beside it, so two packs in one directory
/// keep one each.
pub fn modules_path(pack: &Path) -> PathBuf {
    if pack.file_name().is_some_and(|name| name == "qml.pack") {
        return pack.with_file_name(MODULES_FILE);
    }
    let mut name = pack.file_stem().unwrap_or_default().to_os_string();
    name.push(".modules.rs");
    pack.with_file_name(name)
}

/// Where a build writes what the program built with the pack `pack`
/// kept, named as its reach is ([`reach_path`]): [`KEPT_FILE`] beside a
/// `qml.pack`, else `<pack's stem>.kept.json` beside it.
pub fn kept_path(pack: &Path) -> PathBuf {
    if pack.file_name().is_some_and(|name| name == "qml.pack") {
        return pack.with_file_name(KEPT_FILE);
    }
    let mut name = pack.file_stem().unwrap_or_default().to_os_string();
    name.push(".kept.json");
    pack.with_file_name(name)
}

/// `modules.rs`'s `KEPT`: the program's kept set in the binary form
/// ([`Installed::to_binary`]) that [`Installed::find`] reads out of its
/// bytes and [`App::update`](crate::App::update) takes.
fn kept_rs(installed: &Installed) -> String {
    let bytes: String = installed
        .to_binary()
        .into_iter()
        .flat_map(std::ascii::escape_default)
        .map(char::from)
        .collect();
    format!(
        "\n/// What the program kept (docs/research/14-tree-shaking.md §7, S9): what an\n\
         /// update of its QML is checked against (`ljos::App::update`, `ljos update`).\n\
         #[allow(dead_code)]\n\
         #[used]\n\
         pub static KEPT: &[u8] = b\"{bytes}\";\n"
    )
}

/// Writes `text` as the file at `path`.
fn write_file(path: PathBuf, text: impl AsRef<[u8]>) -> Result<(), BuildError> {
    std::fs::write(&path, text).map_err(|source| BuildError::Write { path, source })
}

/// Writes the pack and hands back the files as the program will read
/// them from it: compiled code is matched to a file by the content of
/// what the program loads.
fn write_pack(pack: &[u8], out: &Path) -> Result<MapSource, BuildError> {
    std::fs::write(out, pack).map_err(|source| BuildError::Write {
        path: out.to_path_buf(),
        source,
    })?;
    MapSource::from_pack(pack).map_err(BuildError::Pack)
}

/// What the generator made of one file.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct CompiledFile {
    /// The key the file is known by (`Main`).
    pub key: String,
    /// Its expressions that run compiled code.
    pub compiled: usize,
    /// Those that run dynamically, each with why: `(expression, reason)`.
    pub refused: Vec<(u32, String)>,
}

/// Where the Rust of a pack's own files goes.
#[derive(Clone, Copy, Debug)]
enum OwnRust {
    /// Into `modules.rs`, that of what a program without the JS engine
    /// would refuse.
    Beside,
    /// Into a file of its own, all of it, which the program registers
    /// ([`Options::compile_dirs_to_rust`]).
    Apart,
}

/// Compiles the files of `source` to Rust as `out`. An expression of a
/// component `dead` says the pack dropped has no Rust, and is neither
/// compiled nor reported refused: nothing runs it.
fn write_rust(
    source: &MapSource,
    dead: &DeadCode,
    oracle: &EngineOracle,
    out: &Path,
) -> Result<Vec<CompiledFile>, BuildError> {
    use ljos_engine::ComponentSource as _;

    let mut generated = Vec::new();
    // By file, of each expression, whether it is of a component dropped.
    let mut dropped: Vec<Vec<bool>> = Vec::new();
    for key in source.keys() {
        if let Some(file) = source.load(key) {
            let left_out: Vec<bool> = dead
                .components_of(&file.dialect.file_name(key))
                .map(|names| {
                    let within = ljos_compiler::prune::written_in(&file, names);
                    file.exprs
                        .iter()
                        .map(|e| {
                            within
                                .get(e.scope.component.index())
                                .copied()
                                .unwrap_or(false)
                        })
                        .collect()
                })
                .unwrap_or_default();
            generated.push((
                key.to_owned(),
                ljos_compiler::aot::generate_without(&file, oracle, RUNTIME, &left_out),
            ));
            dropped.push(left_out);
        }
    }
    let named: Vec<(&str, &ljos_aot::Generated)> =
        generated.iter().map(|(k, g)| (k.as_str(), g)).collect();
    let rust = ljos_aot::assemble(RUNTIME, &named);
    std::fs::write(out, rust).map_err(|source| BuildError::Write {
        path: out.to_path_buf(),
        source,
    })?;
    Ok(generated
        .iter()
        .zip(&dropped)
        .map(|((key, g), dropped)| CompiledFile {
            key: key.clone(),
            compiled: g.compiled(),
            refused: g
                .outcomes
                .iter()
                .enumerate()
                .filter(|&(i, _)| !dropped.get(i).copied().unwrap_or(false))
                .filter_map(|(i, o)| match o {
                    ljos_aot::Outcome::Refused(why) => Some((i as u32, why.to_string())),
                    ljos_aot::Outcome::Compiled => None,
                })
                .collect(),
        })
        .collect())
}

fn rerun_if_changed(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rerun_if_changed(&p);
        } else {
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
}
