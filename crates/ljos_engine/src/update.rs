//! What a shaken program was built with, and what an update of its QML
//! needs of it (docs/research/14-tree-shaking.md §7, S9).
//!
//! A shaken program links only the types, style files and dependencies
//! its QML reached when it was built. An update shipped to it later (a
//! new pack of compiled QML for the program already installed) may reach
//! more, which the program does not have: it would fail where it got
//! there. So the build writes what it kept into the program
//! ([`Installed`]), the tool that makes an update writes what the update
//! reaches into its pack ([`Wants`]), and the program checks the one
//! against the other before it runs the update ([`check`]). One that does
//! not fit is refused with what is missing ([`Missing`]), and the program
//! goes on with the pack it was built with. A program that does not shake
//! keeps everything, so it takes any update built for it.
//!
//! What an update carries in its own pack is not checked: its pictures,
//! fonts and catalogues travel in it, built with the program's own
//! choices (its locales, the fonts it cuts), as do its component files.
//!
//! The program carries its kept set, and an update what it reaches, in a
//! binary form read as the pack is read (`to_binary`, `from_binary`), so
//! the check links no JSON reader. The JSON form (`to_json`, `from_json`)
//! is for people and tools: the `kept.json` a build writes beside its
//! pack, and what `ljos check --kept` writes.
//!
//! A program built with an update key ([`Installed::update_key`]) takes
//! only updates signed with it ([`signed`]), checked before anything else
//! of the update is read. A program that takes updates into slots
//! ([`Slots`]) runs a new one on trial and keeps it only after a healthy
//! start ([`Trial`]).

use crate::collections::{BTreeMap, BTreeSet};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::loader::{MapSource, PACK_VERSION};

mod binary;
pub mod signed;
// The slots keep their updates in files and time a trial by the clock.
#[cfg(feature = "std")]
mod slots;

#[cfg(feature = "std")]
pub use slots::{
    Pack, RolledBack, Slot, Slots, Start, State, TRIAL_MS_VAR, TRIAL_QUIET, Trial, trial_quiet,
};

/// The version of the compiled form a program reads: a pack of another
/// is refused before it is read.
pub const IR: u32 = ljos_ir::IR_VERSION;

/// The layout of the pack a program reads ([`PACK_VERSION`]): an update
/// of another is one it cannot read at all.
pub const PACK: u32 = PACK_VERSION;

/// The release of Ljós this is: an update made by another may name the
/// toolkit's modules, style files and dependencies otherwise, with no
/// change to the compiled form, so a refusal says when the two differ.
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");

/// Where an update's pack carries what it reaches, in the binary form
/// [`Wants::to_binary`] writes: an address no QML file loads, as the
/// pack's files are found by their paths.
pub const WANTS: &str = "qrc:/ljos/update.bin";

/// Where a pack made before the binary form carried what it reaches, as
/// JSON: what a program built before it reads. An update's pack still
/// carries it beside [`WANTS`], so a program of either kind checks the
/// same record and `ljos update --for` speaks for both. A program built
/// with this version reads only [`WANTS`] and refuses a pack that
/// carries this alone: it links no JSON reader to check it with, and a
/// pack it cannot check is never run as one that says nothing.
pub const LEGACY_WANTS: &str = "qrc:/ljos/update.json";

/// The file a build writes beside its pack with what the program kept, as
/// JSON, for the tool that makes an update when the program is not at
/// hand. The program carries the same in its binary form
/// ([`Installed::to_binary`]); this file is never shipped or read at run
/// time.
pub const KEPT_FILE: &str = "kept.json";

/// The format of [`Wants`] this version writes.
const FORMAT: u32 = 1;

/// The format of [`Installed`] this version writes. Format 2 records the
/// JS engine among the dependencies it links ([`JS`]); a kept set of
/// format 1 never said, and is read as one of a program that links it,
/// which took every update that needed it.
const KEPT_FORMAT: u32 = 2;

/// The JS engine (QuickJS) among a program's [`needs`](Installed::needs)
/// and an update's ([`Wants::needs`]), as `ljos`'s feature names it: a
/// program built without it refuses a file with a binding, handler or
/// function lowered to neither tier, or one that imports a script.
pub const JS: &str = "js";

/// What a program was built with: what it kept of the toolkit's modules,
/// and the choices of its build an update is built with too. A build
/// writes it into the program (`modules.rs`'s `KEPT`, in the form
/// [`to_binary`](Self::to_binary) writes) and beside its pack
/// ([`KEPT_FILE`], as JSON).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installed {
    pub format: u32,
    /// The version of the compiled form the program reads ([`IR`]).
    pub ir: u32,
    /// The layout of the pack the program reads ([`PACK`]).
    pub pack: u32,
    /// The release of Ljós the program was built with ([`RELEASE`]).
    /// Empty in a kept set written before it was recorded.
    #[serde(default)]
    pub ljos: String,
    /// How the build shook: `none`, `modules` or `types`.
    pub shake: String,
    /// Whether its pack carries the sources a user's file is compiled
    /// against: a program its users change.
    pub sources: bool,
    /// The key of the component it makes as its root.
    pub root: String,
    /// The patterns of the files and types it keeps whatever reaches them
    /// (`--keep`).
    pub keep: Vec<String>,
    /// The styles it keeps whatever its QML was compiled for.
    pub keep_styles: Vec<String>,
    /// The locales whose catalogues it carries, or none for every one.
    pub locales: Option<BTreeSet<String>>,
    /// The patterns of the fonts it cuts to the characters it writes out.
    pub subset_fonts: Vec<String>,
    /// The kinds of files under its QML's directories its pack carries,
    /// by extension, or none for the kinds a build carries unless told
    /// otherwise.
    pub files: Option<Vec<String>>,
    /// Whether its pack drops the files' descriptions, or none for the
    /// build's own choice.
    pub strip_docs: Option<bool>,
    /// Every module the program has, a type of it kept or not: a module
    /// it does not name is one whose crate it was built without.
    pub modules: BTreeSet<String>,
    /// By module, the types it left out.
    pub left_out: BTreeMap<String, BTreeSet<String>>,
    /// The style files it carries (`QtQuick/Controls/Basic/Button.qml`),
    /// or none when it carries every one.
    pub style_files: Option<BTreeSet<String>>,
    /// The dependencies of the runtime it links, as `ljos`'s features
    /// name them (`network`, and [`JS`] for the JS engine), or none when
    /// its build did not say: then none is checked.
    pub needs: Option<BTreeSet<String>>,
    /// The ed25519 public key, as 64 lower-case hex digits, the updates
    /// it takes are signed with (`ljos update --sign`), or none when it
    /// takes them unsigned. Written by the kept set's layout 2 on.
    pub update_key: Option<String>,
}

impl Default for Installed {
    fn default() -> Self {
        Self {
            format: KEPT_FORMAT,
            ir: IR,
            pack: PACK,
            ljos: RELEASE.to_owned(),
            shake: "none".to_owned(),
            sources: false,
            root: "Main".to_owned(),
            keep: Vec::new(),
            keep_styles: Vec::new(),
            locales: None,
            subset_fonts: Vec::new(),
            files: None,
            strip_docs: None,
            modules: BTreeSet::new(),
            left_out: BTreeMap::new(),
            style_files: None,
            needs: None,
            update_key: None,
        }
    }
}

/// What an update's pack reaches of the program it is for: what its
/// tool wrote into it at [`WANTS`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wants {
    pub format: u32,
    /// The version of the compiled form its files are in.
    pub ir: u32,
    /// The layout of its pack ([`PACK`]).
    pub pack: u32,
    /// The release of Ljós that made it ([`RELEASE`]). Empty in wants
    /// written before it was recorded.
    #[serde(default)]
    pub ljos: String,
    /// Whether it carries the sources a user's file is compiled against.
    pub sources: bool,
    /// By module, the types of the toolkit its QML names.
    pub types: BTreeMap<String, BTreeSet<String>>,
    /// The style files its controls are drawn with.
    pub style_files: BTreeSet<String>,
    /// The dependencies of the runtime it needs, as `ljos`'s features name
    /// them, [`JS`] among them when a file of it needs the JS engine.
    pub needs: BTreeSet<String>,
    /// Where its files need the JS engine, as `ljos check --reaches` says
    /// it (`Main.qml:3:5: binding`, `Main.qml: script "logic.js"`), for
    /// the tool that makes the update to say so. Never in the pack: a
    /// program refuses it for [`JS`] in [`needs`](Self::needs).
    #[serde(skip)]
    pub js_places: Vec<String>,
}

impl Default for Wants {
    fn default() -> Self {
        Self {
            format: FORMAT,
            ir: IR,
            pack: PACK,
            ljos: RELEASE.to_owned(),
            sources: false,
            types: BTreeMap::new(),
            style_files: BTreeSet::new(),
            needs: BTreeSet::new(),
            js_places: Vec::new(),
        }
    }
}

/// A kept set or an update's wants that could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReadError {
    /// The text is not one this version reads. The JSON reader's error
    /// as text: a program reads only the binary form, and this type is
    /// in its error, so it holds nothing of the JSON reader's own.
    #[error("not a kept set this version of Ljós reads: {0}")]
    Json(String),
    /// The bytes are not a binary form of what was asked for: another
    /// form, a JSON one, or no kept set at all.
    #[error("{what} is not one Ljós wrote (it does not begin `{mark}`)")]
    Foreign { what: &'static str, mark: String },
    /// A binary form of another layout: written by another release of
    /// Ljós.
    #[error(
        "{what} is of layout {found}, and this version of Ljós reads layout {reads}: make it with this version"
    )]
    Layout {
        what: &'static str,
        found: u32,
        reads: u32,
    },
    /// A binary form that ends before its length or its fields do.
    #[error("{what} is cut short")]
    Cut { what: &'static str },
    /// A binary form whose fields do not read: a flag other than 0 or 1,
    /// a name past its table, a name that is not UTF-8, or bytes after
    /// it.
    #[error("{what} is damaged: {why}")]
    Damaged {
        what: &'static str,
        why: &'static str,
    },
    /// An update's pack that says what it reaches only in the JSON form
    /// of a release before the binary one ([`LEGACY_WANTS`]): this
    /// program cannot check it, so it does not run it.
    #[error(
        "it says what it reaches only as JSON, as a release of Ljós before {RELEASE} wrote it, which this program does not read: make it again with `ljos update` of this release"
    )]
    Legacy,
    /// The program's bytes hold no kept set: a build that did not write
    /// one, or one whose program does not name `KEPT`.
    #[error(
        "it carries no kept set: build it with this version of Ljós, or give the {KEPT_FILE} its build wrote"
    )]
    Unmarked,
}

impl Installed {
    /// Whether the program shook: one that did not keeps every type,
    /// style file and dependency.
    pub fn is_shaken(&self) -> bool {
        self.shake != "none"
    }

    /// As people and tools read it: the `kept.json` a build writes
    /// beside its pack. A program carries [`to_binary`](Self::to_binary)'s
    /// form.
    pub fn to_json(&self) -> String {
        // Of strings, sets and maps alone, which always serialise.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// From [`to_json`](Self::to_json)'s text.
    pub fn from_json(text: &str) -> Result<Self, ReadError> {
        serde_json::from_str::<Self>(text)
            .map(Self::of_its_format)
            .map_err(|e| ReadError::Json(e.to_string()))
    }

    /// Whether its program checks an update's need of the JS engine
    /// ([`JS`]). One whose kept set is of format 1 does not record the
    /// engine among what it links, so it refuses an update that names it,
    /// though it links it: an update made for it does not name it.
    pub fn records_js(&self) -> bool {
        self.format >= KEPT_FORMAT
    }

    /// As the program that reads it links the JS engine (`links`, its
    /// `ljos`'s `js` feature): the program knows, whatever its build
    /// script said ([`JS`]), so an update a file of which it could not run
    /// is refused whole, and the program runs the pack it was built with.
    /// One that says nothing of its needs checks none, the engine included.
    #[must_use]
    pub fn linking_js(mut self, links: bool) -> Self {
        if let Some(needs) = &mut self.needs {
            if links {
                needs.insert(JS.to_owned());
            } else {
                needs.remove(JS);
            }
        }
        self
    }

    /// As this version reads it: a kept set of format 1, which did not
    /// record the JS engine, is one of a program that links it.
    pub(crate) fn of_its_format(mut self) -> Self {
        if self.format < KEPT_FORMAT
            && let Some(needs) = &mut self.needs
        {
            needs.insert(JS.to_owned());
        }
        self
    }

    /// The kept set of a file given for a program: the [`KEPT_FILE`] its
    /// build wrote, a file of the binary form, or the program's binary,
    /// which carries the binary form among its other bytes
    /// ([`find`](Self::find)). Which it is, is told by how the file
    /// begins, never by whether the binary form's mark is somewhere in
    /// it: a `kept.json` may name a file called `LJOSKEPT.png`, and a
    /// program's bytes never begin `{`. For tools: a program reads its
    /// own kept set with [`from_binary`](Self::from_binary). A program
    /// built before the binary form carries its kept set as JSON after
    /// its own mark ([`find_legacy`](Self::find_legacy)), and is read
    /// too: it reads an update's record as JSON, which an update still
    /// carries ([`LEGACY_WANTS`]), so it is one an update is made for.
    pub fn read(bytes: &[u8]) -> Result<Self, ReadError> {
        let text = bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes);
        if text.trim_ascii_start().starts_with(b"{") {
            let text = core::str::from_utf8(text).map_err(|e| ReadError::Json(e.to_string()))?;
            return Self::from_json(text);
        }
        match Self::find(bytes) {
            Some(Ok(installed)) => Ok(installed),
            found => match Self::find_legacy(bytes) {
                Some(legacy) => legacy,
                None => found.unwrap_or(Err(ReadError::Unmarked)),
            },
        }
    }

    /// The kept set a program built before the binary form carries:
    /// `LJOS-KEPT/1:`, its length in eight digits, a colon and the JSON.
    /// Each place the mark is found is read until one is a kept set, as
    /// [`find`](Self::find) reads the binary form's. For tools only.
    fn find_legacy(bytes: &[u8]) -> Option<Result<Self, ReadError>> {
        // Made at run time, so that the tool that looks for it does not
        // find its own constant.
        let mark = ["LJOS-", "KEPT/1:"].concat();
        let mark = mark.as_bytes();
        let mut first_error = None;
        let mut at = 0;
        while let Some(found) = bytes[at..]
            .windows(mark.len())
            .position(|window| window == mark)
        {
            let start = at + found + mark.len();
            at = start;
            let Some(len) = bytes
                .get(start..start + 8)
                .and_then(|digits| core::str::from_utf8(digits).ok())
                .and_then(|digits| digits.parse::<usize>().ok())
            else {
                continue;
            };
            let Some(json) = bytes
                .get(start + 9..)
                .and_then(|rest| rest.get(..len))
                .and_then(|json| core::str::from_utf8(json).ok())
            else {
                continue;
            };
            match Self::from_json(json) {
                Ok(installed) => return Some(Ok(installed)),
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
        first_error.map(Err)
    }

    /// Whether the program takes an update that reaches `wants`: nothing,
    /// or what it is missing. A program that did not shake has every
    /// type, style file and dependency of the modules it was built with.
    /// What is missing comes boxed: it names every module, type, file and
    /// dependency, and an `Ok` should not carry its size.
    pub fn takes(&self, wants: &Wants) -> Result<(), Box<Missing>> {
        let mut missing = Missing::default();
        if wants.ir != self.ir {
            missing.ir = Some((wants.ir, self.ir));
        }
        if wants.pack != self.pack {
            missing.pack = Some((wants.pack, self.pack));
        }
        if self.sources && !wants.sources {
            missing.sources = true;
        }
        for (module, names) in &wants.types {
            if !self.modules.contains(module) {
                missing.modules.insert(module.clone(), names.clone());
                continue;
            }
            let Some(left_out) = self.left_out.get(module) else {
                continue;
            };
            let names: BTreeSet<String> = names.intersection(left_out).cloned().collect();
            if !names.is_empty() {
                missing.types.insert(module.clone(), names);
            }
        }
        if let Some(carried) = &self.style_files {
            missing.style_files = wants.style_files.difference(carried).cloned().collect();
        }
        if let Some(linked) = &self.needs {
            missing.needs = wants.needs.difference(linked).cloned().collect();
            if missing.needs.contains(JS) {
                missing.js_places = wants.js_places.clone();
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            // Not a refusal of its own: a release says nothing of what a
            // program has. It says why the rest may be missing.
            if !wants.ljos.is_empty() && !self.ljos.is_empty() && wants.ljos != self.ljos {
                missing.releases = Some((wants.ljos.clone(), self.ljos.clone()));
            }
            Err(Box::new(missing))
        }
    }
}

impl Wants {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, ReadError> {
        serde_json::from_str(text).map_err(|e| ReadError::Json(e.to_string()))
    }

    /// What the pack `source` says it reaches, or none when it says
    /// nothing: a pack its tool did not make as an update. A pack that
    /// says it only in the JSON form of an earlier release
    /// ([`LEGACY_WANTS`]) says something this cannot read
    /// ([`ReadError::Legacy`]), never nothing: read as nothing, a program
    /// that did not shake would take it unchecked.
    pub fn of(source: &MapSource) -> Option<Result<Self, ReadError>> {
        match source.resource(WANTS) {
            Some(bytes) => Some(Self::from_binary(bytes)),
            None => source
                .resource(LEGACY_WANTS)
                .map(|_| Err(ReadError::Legacy)),
        }
    }

    /// Puts this into `source`, where [`of`](Self::of) reads it, in the
    /// binary form ([`to_binary`](Self::to_binary)), and as JSON at
    /// [`LEGACY_WANTS`], where a program built before the binary form
    /// reads it: `ljos update --for` checks a kept set by the rules both
    /// kinds of program share, so the pack it calls a fit must be one
    /// either kind can check. The tool that writes it links the JSON
    /// writer; a program that checks it does not.
    pub fn put(&self, source: &mut MapSource) {
        source.insert_resource(WANTS, self.to_binary());
        source.insert_resource(LEGACY_WANTS, self.to_json().into_bytes());
    }
}

/// What a program lacks of what an update reaches: the update is refused,
/// and the program runs the pack it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    /// The update's compiled form and the program's, when they differ.
    pub ir: Option<(u32, u32)>,
    /// The update's pack layout and the program's, when they differ.
    pub pack: Option<(u32, u32)>,
    /// The releases of Ljós that made the update and built the program,
    /// when they differ. Never missing on its own: it is said beside what
    /// is, as a likely reason for it.
    pub releases: Option<(String, String)>,
    /// The program compiles its users' files against the sources its pack
    /// carries, and the update carries none.
    pub sources: bool,
    /// By module, what the update names of a module the program was built
    /// without.
    pub modules: BTreeMap<String, BTreeSet<String>>,
    /// By module, the types the update names that the program left out.
    pub types: BTreeMap<String, BTreeSet<String>>,
    /// The style files the update's controls are drawn with that the
    /// program does not carry.
    pub style_files: BTreeSet<String>,
    /// The dependencies the update needs that the program is built
    /// without, as `ljos`'s features name them ([`JS`] for the JS engine).
    pub needs: BTreeSet<String>,
    /// Where the update's files need the JS engine, when the program is
    /// built without it and the tool that made the update said
    /// ([`Wants::js_places`]).
    pub js_places: Vec<String>,
}

impl Missing {
    pub fn is_empty(&self) -> bool {
        self.ir.is_none()
            && self.pack.is_none()
            && !self.sources
            && self.modules.is_empty()
            && self.types.is_empty()
            && self.style_files.is_empty()
            && self.needs.is_empty()
    }

    /// What the program would be built with to take the update, as the
    /// bundle takes it: `--keep QtQuick.Canvas --with network`.
    pub fn flags(&self) -> String {
        let mut flags: Vec<String> = Vec::new();
        for (module, names) in &self.types {
            flags.extend(names.iter().map(|name| format!("--keep {module}.{name}")));
        }
        flags.extend(self.style_files.iter().map(|file| format!("--keep {file}")));
        // The bundle keeps the JS engine with `--js`, not `--with`.
        let needs: Vec<&str> = self
            .needs
            .iter()
            .map(String::as_str)
            .filter(|need| *need != JS)
            .collect();
        if !needs.is_empty() {
            flags.push(format!("--with {}", needs.join(",")));
        }
        if self.needs.contains(JS) {
            flags.push("--js".to_owned());
        }
        flags.join(" ")
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let built_with = |f: &mut fmt::Formatter<'_>| match &self.releases {
            Some((update, program)) => write!(
                f,
                " (the update was made by Ljós {update}, the program built with Ljós {program})"
            ),
            None => Ok(()),
        };
        if let Some((update, program)) = self.ir {
            write!(
                f,
                "the update is compiled for version {update} of Ljós's compiled QML, and this program reads version {program}: build the update with the Ljós the program was built with"
            )?;
            return built_with(f);
        }
        if let Some((update, program)) = self.pack {
            write!(
                f,
                "the update is a pack of layout {update}, and this program reads layout {program}: build the update with the Ljós the program was built with"
            )?;
            return built_with(f);
        }
        let mut what: Vec<String> = Vec::new();
        for (module, names) in &self.modules {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            what.push(format!(
                "the module {module} ({}), which it was built without",
                names.join(", ")
            ));
        }
        for (module, names) in &self.types {
            what.extend(names.iter().map(|name| format!("{module}.{name}")));
        }
        what.extend(
            self.style_files
                .iter()
                .map(|file| format!("the style file {file}")),
        );
        what.extend(
            self.needs
                .iter()
                .filter(|need| *need != JS)
                .map(|need| format!("the dependency {need}")),
        );
        if self.needs.contains(JS) {
            // Where, as `ljos check --reaches` says it: the first place
            // the program would refuse, and how many more.
            what.push(match self.js_places.split_first() {
                None => "the JS engine".to_owned(),
                Some((first, [])) => format!("the JS engine ({first})"),
                Some((first, [_])) => format!("the JS engine ({first}, and 1 more place)"),
                Some((first, rest)) => {
                    format!("the JS engine ({first}, and {} more places)", rest.len())
                }
            });
        }
        if !what.is_empty() {
            write!(
                f,
                "the update reaches what this program was built without: {}",
                what.join(", ")
            )?;
            let flags = self.flags();
            if self.modules.is_empty() && !flags.is_empty() {
                write!(f, "; build the program again keeping them ({flags})")?;
            } else {
                f.write_str("; build the program again from the update's QML")?;
            }
        }
        if self.sources {
            if !what.is_empty() {
                f.write_str("; and ")?;
            }
            f.write_str(
                "the update carries no sources, which this program compiles its users' files against: make it for this program",
            )?;
        }
        built_with(f)
    }
}

impl core::error::Error for Missing {}

/// Why a program does not run an update's pack.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Refused {
    /// The program's kept set could not be read.
    #[error("the program's kept set cannot be read: {0}")]
    Installed(ReadError),
    /// The pack could not be read.
    #[error("the update cannot be read: {0}")]
    Unreadable(String),
    /// The pack does not say what it reaches, and the program shook: it
    /// cannot tell whether it has it.
    #[error(
        "the update does not say what it reaches, so this shaken program cannot tell whether it has it: make it with `ljos update` for this program"
    )]
    Unsaid,
    /// What the pack says it reaches could not be read.
    #[error("what the update reaches cannot be read: {0}")]
    Wants(ReadError),
    /// The program lacks what the pack reaches.
    #[error(transparent)]
    Missing(#[from] Box<Missing>),
    /// The program takes only updates signed with its key, and the pack
    /// is not signed.
    #[error(
        "the update is not signed, and this program takes only updates signed with its key {key}: sign it with `ljos update --sign` and the program's key"
    )]
    Unsigned {
        /// The program's key, as hex.
        key: String,
    },
    /// The pack is signed with a key that is not the program's.
    #[error(
        "the update is signed with the key {found}, and this program takes only updates signed with its key {key}: sign it with `ljos update --sign` and the program's key"
    )]
    OtherKey {
        /// The key the update is signed with, as hex.
        found: String,
        /// The program's key, as hex.
        key: String,
    },
    /// The pack's signature is not its key's over it: it was changed
    /// after it was signed.
    #[error(
        "its signature does not match the update, which was changed after it was signed: sign it again with `ljos update --sign`"
    )]
    BadSignature,
    /// The pack begins as a signed one and cannot be opened.
    #[error("{0}: sign it again with `ljos update --sign`")]
    Signed(#[from] signed::SignedError),
}

/// The pack in `bytes` once its signature is checked: the program
/// `installed` describes takes it signed with its own key alone when it
/// has one; one with none takes it unsigned, or signed with the key it
/// names and checked against that.
pub fn verified<'a>(installed: &Installed, bytes: &'a [u8]) -> Result<&'a [u8], Refused> {
    let Some(opened) = signed::open(bytes) else {
        return match &installed.update_key {
            Some(key) => Err(Refused::Unsigned { key: key.clone() }),
            None => Ok(bytes),
        };
    };
    let envelope = opened?;
    if let Some(key) = &installed.update_key {
        let found = envelope.key_hex();
        if found != *key {
            return Err(Refused::OtherKey {
                found,
                key: key.clone(),
            });
        }
    }
    if envelope.verifies() {
        Ok(envelope.pack)
    } else {
        Err(Refused::BadSignature)
    }
}

/// The files of the update `pack` when the program `installed` describes
/// takes it, or why it does not. Its signature is checked first
/// ([`verified`]), so nothing of a pack that is refused for it is read. A
/// program that did not shake takes a pack that says nothing of what it
/// reaches: it has every type.
pub fn check(installed: &Installed, pack: &[u8]) -> Result<MapSource, Refused> {
    let pack = verified(installed, pack)?;
    let source = MapSource::from_pack(pack).map_err(|e| Refused::Unreadable(e.to_string()))?;
    match Wants::of(&source) {
        Some(Ok(wants)) => installed.takes(&wants)?,
        Some(Err(e)) => return Err(Refused::Wants(e)),
        None if installed.is_shaken() => return Err(Refused::Unsaid),
        None => {
            // Not said, so read from the pack itself: a program whose
            // users' files compile against its sources needs them.
            let wants = Wants {
                sources: source.trailer().is_some(),
                ..Wants::default()
            };
            installed.takes(&wants)?;
        }
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|&item| item.to_owned()).collect()
    }

    fn shaken() -> Installed {
        Installed {
            shake: "types".to_owned(),
            modules: set(&["QtQuick", "QtQuick.Shapes", "QtQuick.Controls"]),
            left_out: [
                ("QtQuick".to_owned(), set(&["Canvas"])),
                ("QtQuick.Shapes".to_owned(), set(&["Shape", "ShapePath"])),
            ]
            .into_iter()
            .collect(),
            style_files: Some(set(&["QtQuick/Controls/Basic/Button.qml"])),
            needs: Some(set(&["regex"])),
            ..Installed::default()
        }
    }

    fn wanting(types: &[(&str, &[&str])]) -> Wants {
        Wants {
            types: types
                .iter()
                .map(|(module, names)| ((*module).to_owned(), set(names)))
                .collect(),
            ..Wants::default()
        }
    }

    #[test]
    fn an_update_of_what_the_program_kept_fits() {
        let mut wants = wanting(&[("QtQuick", &["Item", "Rectangle"])]);
        wants.style_files = set(&["QtQuick/Controls/Basic/Button.qml"]);
        wants.needs = set(&["regex"]);
        assert_eq!(shaken().takes(&wants), Ok(()));
    }

    #[test]
    fn an_update_reaching_what_was_left_out_is_refused_naming_it() {
        let mut wants = wanting(&[("QtQuick", &["Item"]), ("QtQuick.Shapes", &["Shape"])]);
        wants.style_files = set(&["QtQuick/Controls/Basic/Slider.qml"]);
        wants.needs = set(&["network"]);
        let missing = shaken().takes(&wants).unwrap_err();
        assert_eq!(missing.types["QtQuick.Shapes"], set(&["Shape"]));
        let text = missing.to_string();
        assert!(text.contains("QtQuick.Shapes.Shape"), "{text}");
        assert!(
            text.contains("the style file QtQuick/Controls/Basic/Slider.qml"),
            "{text}"
        );
        assert!(text.contains("the dependency network"), "{text}");
        assert!(
            text.contains(
                "--keep QtQuick.Shapes.Shape --keep QtQuick/Controls/Basic/Slider.qml --with network"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_module_the_program_was_built_without_is_named() {
        let wants = wanting(&[("QtQuick3D", &["View3D"])]);
        let text = shaken().takes(&wants).unwrap_err().to_string();
        assert!(
            text.contains("the module QtQuick3D (View3D), which it was built without"),
            "{text}"
        );
    }

    #[test]
    fn a_program_that_did_not_shake_takes_any_update_of_its_modules() {
        let installed = Installed {
            modules: set(&["QtQuick", "QtQuick.Shapes"]),
            ..Installed::default()
        };
        let mut wants = wanting(&[("QtQuick", &["Canvas"]), ("QtQuick.Shapes", &["Shape"])]);
        wants.style_files = set(&["QtQuick/Controls/Material/Slider.qml"]);
        wants.needs = set(&["network", "markdown"]);
        assert_eq!(installed.takes(&wants), Ok(()));
    }

    #[test]
    fn another_compiled_form_is_refused() {
        let wants = Wants {
            ir: IR + 1,
            ..Wants::default()
        };
        let text = shaken().takes(&wants).unwrap_err().to_string();
        assert!(text.contains(&format!("version {}", IR + 1)), "{text}");
    }

    #[test]
    fn another_pack_layout_is_refused() {
        let wants = Wants {
            pack: PACK + 1,
            ..Wants::default()
        };
        let missing = shaken().takes(&wants).unwrap_err();
        assert_eq!(missing.pack, Some((PACK + 1, PACK)));
        let text = missing.to_string();
        assert!(text.contains(&format!("layout {}", PACK + 1)), "{text}");
        // And the program refuses its bytes before it reads its wants.
        let mut pack = MapSource::new().to_pack().unwrap();
        pack[8..12].copy_from_slice(&(PACK_VERSION + 1).to_le_bytes());
        let refused = check(&Installed::default(), &pack).unwrap_err();
        assert!(matches!(refused, Refused::Unreadable(_)), "{refused}");
        assert!(refused.to_string().contains("rebuild"), "{refused}");
    }

    #[test]
    fn another_release_is_named_beside_what_is_missing_and_alone_refuses_nothing() {
        let older = Installed {
            ljos: "0.1.0".to_owned(),
            ..shaken()
        };
        let newer = Wants {
            ljos: "0.2.0".to_owned(),
            ..wanting(&[("QtQuick.Shapes", &["Shape"])])
        };
        let text = older.takes(&newer).unwrap_err().to_string();
        assert!(
            text.contains("(the update was made by Ljós 0.2.0, the program built with Ljós 0.1.0)"),
            "{text}"
        );
        let fits = Wants {
            ljos: "0.2.0".to_owned(),
            ..wanting(&[("QtQuick", &["Item"])])
        };
        assert_eq!(older.takes(&fits), Ok(()));
        // A kept set from before the release was recorded reads as none.
        let mut json: serde_json::Value = serde_json::from_str(&older.to_json()).unwrap();
        json.as_object_mut().unwrap().remove("ljos");
        let unsaid = Installed::from_json(&json.to_string()).unwrap();
        assert_eq!(unsaid.ljos, "");
        assert!(
            !unsaid
                .takes(&newer)
                .unwrap_err()
                .to_string()
                .contains("made by")
        );
    }

    #[test]
    fn a_program_its_users_change_needs_the_sources() {
        let installed = Installed {
            sources: true,
            ..Installed::default()
        };
        let missing = installed.takes(&Wants::default()).unwrap_err();
        assert!(missing.sources);
        let with = Wants {
            sources: true,
            ..Wants::default()
        };
        assert_eq!(installed.takes(&with), Ok(()));
    }

    /// An update that needs the JS engine, at `places`.
    fn needing_js(places: &[&str]) -> Wants {
        Wants {
            needs: BTreeSet::from([JS.to_owned()]),
            js_places: places.iter().map(|&place| place.to_owned()).collect(),
            ..Wants::default()
        }
    }

    #[test]
    fn a_program_built_without_the_js_engine_refuses_an_update_that_needs_it_saying_where() {
        let without = Installed {
            needs: Some(BTreeSet::from(["regex".to_owned()])),
            ..Installed::default()
        };
        let missing = without
            .takes(&needing_js(&[
                "Main.qml:3:3: binding",
                "Main.qml:4:3: binding",
            ]))
            .unwrap_err();
        assert_eq!(missing.needs, BTreeSet::from([JS.to_owned()]));
        let said = missing.to_string();
        assert!(
            said.contains("the JS engine (Main.qml:3:3: binding, and 1 more place)"),
            "{said}"
        );
        assert!(!said.contains("the dependency js"), "{said}");
        assert_eq!(missing.flags(), "--js");
        // The program says it without the places, which its pack does not
        // carry.
        let at_runtime = without.takes(&needing_js(&[])).unwrap_err();
        assert!(
            at_runtime.to_string().contains("the JS engine;"),
            "{at_runtime}"
        );
        let with = Installed {
            needs: Some(BTreeSet::from([JS.to_owned()])),
            ..Installed::default()
        };
        assert_eq!(with.takes(&needing_js(&["Main.qml:3:3: binding"])), Ok(()));
    }

    #[test]
    fn a_kept_set_from_before_the_js_engine_was_recorded_takes_an_update_that_needs_it() {
        let before = Installed {
            format: 1,
            needs: Some(BTreeSet::new()),
            ..Installed::default()
        };
        for read in [
            Installed::from_json(&before.to_json()).unwrap(),
            Installed::read(&before.to_binary()).unwrap(),
        ] {
            assert_eq!(read.takes(&needing_js(&[])), Ok(()));
            // Its program does not check the engine: an update made for
            // it does not name it.
            assert!(!read.records_js());
        }
        assert!(Installed::default().records_js());
        // One that says nothing of its needs checks none, the engine
        // included.
        let unsaid = Installed {
            format: 1,
            ..Installed::default()
        };
        assert_eq!(Installed::from_json(&unsaid.to_json()).unwrap().needs, None);
    }

    #[test]
    fn a_program_says_itself_whether_it_links_the_js_engine() {
        // Its build script said it links the engine, but it was built
        // without: it refuses an update that needs it.
        let said_with = Installed {
            needs: Some(BTreeSet::from([JS.to_owned(), "regex".to_owned()])),
            ..Installed::default()
        };
        let missing = said_with
            .clone()
            .linking_js(false)
            .takes(&needing_js(&[]))
            .unwrap_err();
        assert_eq!(missing.needs, BTreeSet::from([JS.to_owned()]));
        assert_eq!(
            said_with.clone().linking_js(true).needs,
            said_with.needs,
            "the other needs stay"
        );
        // Said without, but it links the engine: it takes the update.
        let said_without = Installed {
            needs: Some(BTreeSet::new()),
            ..Installed::default()
        };
        assert_eq!(
            said_without.linking_js(true).takes(&needing_js(&[])),
            Ok(())
        );
        // One that says nothing of its needs checks none.
        assert_eq!(Installed::default().linking_js(false).needs, None);
    }

    #[test]
    fn the_kept_set_is_found_in_a_programs_bytes() {
        let installed = shaken();
        // A mark with no kept set after it, as the reader's own
        // constants might hold, is passed over.
        let mut program = b"\x7fELF...LJOSKEPTgarbage...".to_vec();
        program.extend_from_slice(&installed.to_binary());
        program.extend_from_slice(b"\0more code");
        assert_eq!(Installed::find(&program).unwrap().unwrap(), installed);
        assert!(Installed::find(b"no mark here").is_none());
        // A mark and nothing that reads says why.
        let damaged = Installed::find(b"LJOSKEPT\x01\0").unwrap().unwrap_err();
        assert!(matches!(damaged, ReadError::Cut { .. }), "{damaged}");
        // The file a build writes beside its pack.
        assert_eq!(
            Installed::from_json(&installed.to_json()).unwrap(),
            installed
        );
    }

    /// A kept set with every field given, none left at its default.
    fn every_field() -> Installed {
        Installed {
            ljos: "0.1.0".to_owned(),
            sources: true,
            root: "app/Main".to_owned(),
            keep: vec!["QtQuick.Canvas".to_owned(), "images/*.png".to_owned()],
            keep_styles: vec!["Material".to_owned()],
            locales: Some(set(&["de", "is"])),
            subset_fonts: vec!["fonts/*.ttf".to_owned()],
            files: Some(vec!["qml".to_owned(), "svg".to_owned()]),
            strip_docs: Some(false),
            update_key: Some(signed::to_hex(&signed::public_key(&[1; 32]))),
            ..shaken()
        }
    }

    #[test]
    fn a_kept_set_of_layout_one_reads_as_one_that_takes_any_update() {
        // Layout 1 ended at `needs`: the same form without the key's flag.
        let installed = shaken();
        let mut form = installed.to_binary();
        assert_eq!(form.pop(), Some(0));
        form[8..12].copy_from_slice(&1u32.to_le_bytes());
        let len = u32::from_le_bytes(form[12..16].try_into().unwrap()) - 1;
        form[12..16].copy_from_slice(&len.to_le_bytes());
        assert_eq!(Installed::from_binary(&form).unwrap(), installed);
        // An update's record stays at its own layout, which programs built
        // before read.
        assert_eq!(binary::WANT_LAYOUT, 1);
        let wants = Wants::default().to_binary();
        assert_eq!(wants[8..12], 1u32.to_le_bytes());
    }

    #[test]
    fn a_kept_set_whose_update_key_is_not_a_key_is_refused() {
        let installed = Installed {
            update_key: Some("not a key".to_owned()),
            ..shaken()
        };
        let refused = Installed::from_binary(&installed.to_binary()).unwrap_err();
        assert!(matches!(refused, ReadError::Damaged { .. }), "{refused}");
    }

    #[test]
    fn a_keyed_program_takes_only_updates_signed_with_its_key() {
        let seed = [1; 32];
        let keyed = Installed {
            update_key: Some(signed::to_hex(&signed::public_key(&seed))),
            ..Installed::default()
        };
        let pack = MapSource::new().to_pack().unwrap();
        // Unsigned.
        let refused = check(&keyed, &pack).unwrap_err();
        assert!(matches!(refused, Refused::Unsigned { .. }), "{refused}");
        assert!(
            refused.to_string().contains("ljos update --sign"),
            "{refused}"
        );
        // Signed with its key.
        assert!(check(&keyed, &signed::sign(&seed, &pack)).is_ok());
        // Signed with another.
        let refused = check(&keyed, &signed::sign(&[2; 32], &pack)).unwrap_err();
        assert!(matches!(refused, Refused::OtherKey { .. }), "{refused}");
        assert!(
            refused.to_string().contains("ljos update --sign"),
            "{refused}"
        );
        // Changed after it was signed.
        let mut changed = signed::sign(&seed, &pack);
        *changed.last_mut().unwrap() ^= 1;
        let refused = check(&keyed, &changed).unwrap_err();
        assert!(matches!(refused, Refused::BadSignature), "{refused}");
        assert!(
            refused.to_string().contains("ljos update --sign"),
            "{refused}"
        );
    }

    #[test]
    fn a_program_without_a_key_checks_a_signed_update_against_its_own_key() {
        let pack = MapSource::new().to_pack().unwrap();
        let open = Installed::default();
        assert!(check(&open, &pack).is_ok());
        assert!(check(&open, &signed::sign(&[2; 32], &pack)).is_ok());
        let mut changed = signed::sign(&[2; 32], &pack);
        *changed.last_mut().unwrap() ^= 1;
        assert!(matches!(check(&open, &changed), Err(Refused::BadSignature)));
    }

    #[test]
    fn a_kept_set_reads_back_from_its_binary_form() {
        for installed in [every_field(), shaken(), Installed::default()] {
            let form = installed.to_binary();
            assert_eq!(Installed::from_binary(&form).unwrap(), installed);
            assert_eq!(Installed::find(&form).unwrap().unwrap(), installed);
        }
        // A name the set gives twice (a module, and a type's name in
        // another) is in its table once.
        let installed = Installed {
            left_out: [("QtQuick".to_owned(), set(&["QtQuick"]))]
                .into_iter()
                .collect(),
            ..shaken()
        };
        let form = installed.to_binary();
        assert_eq!(Installed::from_binary(&form).unwrap(), installed);
        // QtQuick, QtQuick.Controls, QtQuick.Shapes and the style file
        // QtQuick/Controls/Basic/Button.qml: no name twice.
        let times = form.windows(7).filter(|w| *w == b"QtQuick").count();
        assert_eq!(times, 4);
    }

    #[test]
    fn an_updates_wants_read_back_from_their_binary_form() {
        let mut wants = wanting(&[
            ("QtQuick", &["Item", "Text"]),
            ("QtQuick.Shapes", &["Shape"]),
        ]);
        wants.sources = true;
        wants.ljos = "0.2.0".to_owned();
        wants.style_files = set(&["QtQuick/Controls/Basic/Button.qml"]);
        wants.needs = set(&["network", "regex"]);
        for wants in [wants, Wants::default()] {
            assert_eq!(Wants::from_binary(&wants.to_binary()).unwrap(), wants);
        }
    }

    #[test]
    fn a_binary_form_cut_short_is_refused_saying_so() {
        let form = every_field().to_binary();
        for at in 0..form.len() {
            let refused = Installed::from_binary(&form[..at]).unwrap_err();
            if at < 8 {
                assert!(
                    matches!(refused, ReadError::Foreign { .. }),
                    "{at}: {refused}"
                );
            } else {
                assert!(matches!(refused, ReadError::Cut { .. }), "{at}: {refused}");
                assert_eq!(refused.to_string(), "the kept set is cut short");
            }
        }
        let form = wanting(&[("QtQuick", &["Item"])]).to_binary();
        let refused = Wants::from_binary(&form[..form.len() - 1]).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "the update's record of what it reaches is cut short"
        );
    }

    #[test]
    fn a_foreign_blob_is_refused_saying_what_it_is_not() {
        // JSON, as a kept.json holds, is no binary form.
        let refused = Installed::from_binary(shaken().to_json().as_bytes()).unwrap_err();
        assert!(matches!(refused, ReadError::Foreign { .. }), "{refused}");
        assert_eq!(
            refused.to_string(),
            "the kept set is not one Ljós wrote (it does not begin `LJOSKEPT`)"
        );
        // Nor is an update's record a kept set, or the other way round.
        let wants = Wants::default().to_binary();
        assert!(matches!(
            Installed::from_binary(&wants),
            Err(ReadError::Foreign { .. })
        ));
        assert!(matches!(
            Wants::from_binary(&shaken().to_binary()),
            Err(ReadError::Foreign { .. })
        ));
        // A form of another layout names both.
        let mut form = shaken().to_binary();
        form[8..12].copy_from_slice(&(binary::KEPT_LAYOUT + 1).to_le_bytes());
        let refused = Installed::from_binary(&form).unwrap_err();
        assert!(matches!(refused, ReadError::Layout { .. }), "{refused}");
        let text = refused.to_string();
        assert!(
            text.contains(&format!(
                "layout {}, and this version of Ljós reads layout {}",
                binary::KEPT_LAYOUT + 1,
                binary::KEPT_LAYOUT
            )),
            "{text}"
        );
        // Bytes after the form are not the program's to ignore.
        let mut form = shaken().to_binary();
        form.push(0);
        let refused = Installed::from_binary(&form).unwrap_err();
        assert!(matches!(refused, ReadError::Damaged { .. }), "{refused}");
    }

    /// An update's record put together by hand: its mark, layout and
    /// length, then `body`.
    fn wants_form(body: &[u8]) -> Vec<u8> {
        let mut form = b"LJOSWANT".to_vec();
        form.extend_from_slice(&binary::WANT_LAYOUT.to_le_bytes());
        form.extend_from_slice(&(body.len() as u32).to_le_bytes());
        form.extend_from_slice(body);
        form
    }

    /// The fields of an update's record after its table of names: the
    /// format, IR and pack numbers, the release's name (`ljos`, an index
    /// into the table), the sources flag, then no types, style files or
    /// needs.
    fn wants_fields(ljos: u32, sources: u8) -> Vec<u8> {
        let mut fields = Vec::new();
        for n in [FORMAT, IR, PACK, ljos] {
            fields.extend_from_slice(&n.to_le_bytes());
        }
        fields.push(sources);
        for count in [0u32; 3] {
            fields.extend_from_slice(&count.to_le_bytes());
        }
        fields
    }

    /// A table of one name, `name`'s bytes.
    fn table_of(name: &[u8]) -> Vec<u8> {
        let mut table = 1u32.to_le_bytes().to_vec();
        table.extend_from_slice(&(name.len() as u32).to_le_bytes());
        table.extend_from_slice(name);
        table
    }

    fn damaged_why(refused: ReadError) -> &'static str {
        match refused {
            ReadError::Damaged { why, .. } => why,
            other => panic!("not refused as damaged: {other}"),
        }
    }

    #[test]
    fn a_record_whose_fields_do_not_hold_together_is_refused_never_panics() {
        // The form a hand-made record follows reads back: the cases
        // below each break one thing in it.
        let good = wants_form(&[table_of(b"0.1.0"), wants_fields(0, 1)].concat());
        let read = Wants::from_binary(&good).unwrap();
        assert_eq!(read.ljos, "0.1.0");
        assert!(read.sources);

        // An update's pack is not the program's own: a name's index past
        // its table is refused, not looked up.
        let past = wants_form(&[table_of(b"0.1.0"), wants_fields(7, 1)].concat());
        assert_eq!(
            damaged_why(Wants::from_binary(&past).unwrap_err()),
            "a name's index is past its table"
        );
        let mut source = MapSource::new();
        source.insert_resource(WANTS, past);
        let refused = check(&shaken(), &source.to_pack().unwrap()).unwrap_err();
        assert!(matches!(refused, Refused::Wants(_)), "{refused}");

        // A flag is a 0 or a 1.
        let flag = wants_form(&[table_of(b"0.1.0"), wants_fields(0, 2)].concat());
        assert_eq!(
            damaged_why(Wants::from_binary(&flag).unwrap_err()),
            "a flag is neither 0 nor 1"
        );

        // A name is text.
        let bytes = wants_form(&[table_of(&[0xff, 0xfe]), wants_fields(0, 1)].concat());
        assert_eq!(
            damaged_why(Wants::from_binary(&bytes).unwrap_err()),
            "a name is not UTF-8"
        );

        // A length that counts more than the fields hold.
        let long = wants_form(&[table_of(b"0.1.0"), wants_fields(0, 1), vec![0]].concat());
        assert_eq!(
            damaged_why(Wants::from_binary(&long).unwrap_err()),
            "its length is past its fields"
        );

        // A kept set is read by the same reader: an index past its table
        // is refused there too.
        let mut kept = shaken().to_binary();
        let table_len = u32::from_le_bytes(kept[16..20].try_into().unwrap()) as usize;
        let mut at = 20;
        for _ in 0..table_len {
            let len = u32::from_le_bytes(kept[at..at + 4].try_into().unwrap()) as usize;
            at += 4 + len;
        }
        // Past format, IR and pack: the index of `ljos`.
        at += 12;
        kept[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            damaged_why(Installed::from_binary(&kept).unwrap_err()),
            "a name's index is past its table"
        );
    }

    #[test]
    fn an_update_whose_record_does_not_read_is_refused_naming_why() {
        let mut source = MapSource::new();
        let wants = wanting(&[("QtQuick", &["Item"])]).to_binary();
        source.insert_resource(WANTS, wants[..wants.len() - 4].to_vec());
        let pack = source.to_pack().unwrap();
        let refused = check(&shaken(), &pack).unwrap_err();
        assert!(matches!(refused, Refused::Wants(_)), "{refused}");
        assert!(refused.to_string().contains("is cut short"), "{refused}");
    }

    #[test]
    fn an_update_carries_what_it_reaches_and_is_checked() {
        let mut source = MapSource::new();
        let wants = wanting(&[("QtQuick.Shapes", &["Shape"])]);
        wants.put(&mut source);
        let pack = source.to_pack().unwrap();
        let refused = check(&shaken(), &pack).unwrap_err();
        assert!(matches!(refused, Refused::Missing(_)), "{refused}");
        let every = Installed {
            modules: set(&["QtQuick.Shapes"]),
            ..Installed::default()
        };
        let taken = check(&every, &pack).unwrap();
        assert_eq!(Wants::of(&taken).unwrap().unwrap(), wants);
        // A plain pack says nothing: a shaken program cannot tell.
        let plain = MapSource::new().to_pack().unwrap();
        assert!(matches!(check(&shaken(), &plain), Err(Refused::Unsaid)));
        assert!(check(&every, &plain).is_ok());
    }

    #[test]
    fn an_update_says_what_it_reaches_to_programs_built_before_the_binary_form_too() {
        let mut source = MapSource::new();
        let wants = wanting(&[("QtQuick.Shapes", &["Shape"])]);
        wants.put(&mut source);
        // What a program built before the binary form reads, and checks
        // by the same rules `ljos update --for` does.
        let legacy = source
            .resource(LEGACY_WANTS)
            .expect("the JSON form beside it");
        let read: Wants = serde_json::from_slice(legacy).unwrap();
        assert_eq!(read, wants);
        // A program of this version reads the binary form, never the JSON.
        assert_eq!(Wants::of(&source).unwrap().unwrap(), wants);
    }

    #[test]
    fn an_update_that_says_what_it_reaches_only_as_json_is_refused_by_every_program() {
        // A pack an earlier release made: the JSON form and no binary one.
        let wants = wanting(&[("QtQuick.Shapes", &["Shape"])]);
        let mut source = MapSource::new();
        source.insert_resource(LEGACY_WANTS, wants.to_json().into_bytes());
        let pack = source.to_pack().unwrap();
        // A program that did not shake and was built without the module
        // the update names: read as saying nothing, it would take it.
        let unshaken = Installed {
            modules: set(&["QtQuick"]),
            ..Installed::default()
        };
        assert!(!unshaken.is_shaken());
        for program in [unshaken, shaken()] {
            let refused = check(&program, &pack).unwrap_err();
            assert!(
                matches!(refused, Refused::Wants(ReadError::Legacy)),
                "{refused}"
            );
            assert!(
                refused
                    .to_string()
                    .contains("make it again with `ljos update`"),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_kept_json_is_told_from_a_binary_by_how_it_begins_not_by_the_mark_inside_it() {
        // A kept set that names a file called after the binary form's mark.
        let installed = Installed {
            keep: vec!["assets/LJOSKEPT.png".to_owned()],
            ..shaken()
        };
        let json = installed.to_json();
        assert!(json.contains("LJOSKEPT"));
        assert_eq!(Installed::read(json.as_bytes()).unwrap(), installed);
        // With a byte-order mark and blank lines before it, as an editor
        // may save it.
        let saved = format!("\u{feff}\n  {json}");
        assert_eq!(Installed::read(saved.as_bytes()).unwrap(), installed);
        // A kept.json that does not read says why as JSON, not as a
        // damaged binary form.
        let broken = Installed::read(b"{\"keep\": [\"LJOSKEPT\"").unwrap_err();
        assert!(matches!(broken, ReadError::Json(_)), "{broken}");
        // A file of the binary form, and a program's bytes carrying it.
        let form = installed.to_binary();
        assert_eq!(Installed::read(&form).unwrap(), installed);
        let program = [b"\x7fELF...".as_slice(), &form, b"\0more code"].concat();
        assert_eq!(Installed::read(&program).unwrap(), installed);
        // Neither: no kept set.
        let none = Installed::read(b"\x7fELF no mark here").unwrap_err();
        assert!(matches!(none, ReadError::Unmarked), "{none}");
    }

    #[test]
    fn a_program_built_before_the_binary_form_is_read_for_its_kept_set() {
        // As such a program carries it: a mark, the length in eight
        // digits, a colon and the JSON, among the program's other bytes.
        let installed = shaken();
        let json = serde_json::to_string(&installed).unwrap();
        let mark = ["LJOS-", "KEPT/1:"].concat();
        let embedded = format!("{mark}{:08}:{json}", json.len());
        let program = [
            format!("\x7fELF...{mark}garbage...").as_bytes(),
            embedded.as_bytes(),
            b"\0more code".as_slice(),
        ]
        .concat();
        assert_eq!(Installed::read(&program).unwrap(), installed);
        // One whose JSON does not read says why.
        let json = r#"{"shake": 1}"#;
        let broken = format!("{mark}{:08}:{json}", json.len());
        let program = [b"\x7fELF".as_slice(), broken.as_bytes()].concat();
        let refused = Installed::read(&program).unwrap_err();
        assert!(matches!(refused, ReadError::Json(_)), "{refused}");
    }

    /// An update's record whose table holds one long name and `modules`
    /// short ones, each of those a module whose one type is the long
    /// name: each module's field spells it out again from four bytes.
    fn spelling_out(long: usize, modules: u32) -> Vec<u8> {
        let mut body = (modules + 2).to_le_bytes().to_vec();
        let mut name = |bytes: &[u8]| {
            body.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            body.extend_from_slice(bytes);
        };
        name(&vec![b'T'; long]);
        name(b"0.1.0");
        for module in 0..modules {
            name(format!("m{module}").as_bytes());
        }
        for n in [FORMAT, IR, PACK, 1] {
            body.extend_from_slice(&n.to_le_bytes());
        }
        body.push(0);
        body.extend_from_slice(&modules.to_le_bytes());
        for module in 0..modules {
            for n in [module + 2, 1, 0] {
                body.extend_from_slice(&n.to_le_bytes());
            }
        }
        body.extend_from_slice(&[0; 8]);
        wants_form(&body)
    }

    #[test]
    fn a_record_that_spells_out_far_more_than_it_holds_is_refused_before_it_is_allocated() {
        // Four modules naming a 64 KiB type: four times what it holds,
        // as a record Ljós writes never comes near, still reads.
        let honest = Wants::from_binary(&spelling_out(64 * 1024, 4)).unwrap();
        assert_eq!(honest.types.len(), 4);
        // Four thousand of them would spell out a quarter of a GiB from
        // 64 KiB: refused, as the reader counts before it copies.
        let refused = Wants::from_binary(&spelling_out(64 * 1024, 4096)).unwrap_err();
        assert_eq!(
            damaged_why(refused),
            "its fields spell out names far longer than the record itself"
        );
        // An update's pack carrying one is refused, not run out of memory.
        let mut source = MapSource::new();
        source.insert_resource(WANTS, spelling_out(64 * 1024, 4096));
        let refused = check(&shaken(), &source.to_pack().unwrap()).unwrap_err();
        assert!(matches!(refused, Refused::Wants(_)), "{refused}");
    }
}
