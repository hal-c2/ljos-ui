//! What a shaken build keeps of the standard modules, and the `modules.rs`
//! it writes for the program to register them with
//! (docs/research/14-tree-shaking.md §3, §6.2).
//!
//! The standard modules are registered in parts ([`ljos_engine::Part`],
//! [`crate::registration`]). The build keeps the parts that register what
//! the program's QML reaches, what those types are built on and attach,
//! and what the QML of the toolkit's own types reaches in turn; the
//! program names only those, so the code of the others is not linked in.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::{self, Write as _};
use std::rc::Rc;

use ljos_compiler::reach::{self, Reach, ReachFile};
use ljos_engine::{Engine, MetaRef, Part};
use ljos_front::AnyOracle;

use super::styles::Packs;

/// How much of the standard modules a program built from its QML keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shake {
    /// Every module, as a program that is not built from its QML has them.
    /// A build's own default: shaking is asked for (`mise run bundle`
    /// asks for [`Shake::Types`] unless told otherwise).
    #[default]
    None,
    /// Every type of each module the QML reaches: for a program whose
    /// users restyle it with what the modules it uses already have.
    Modules,
    /// The types the QML reaches, and what they need.
    Types,
}

impl Shake {
    /// As `--shake` takes it: `none`, `modules` or `types`.
    pub fn parse(text: &str) -> Option<Shake> {
        match text {
            "none" => Some(Shake::None),
            "modules" => Some(Shake::Modules),
            "types" => Some(Shake::Types),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Shake::None => "none",
            Shake::Modules => "modules",
            Shake::Types => "types",
        }
    }
}

impl fmt::Display for Shake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A crate the program registers whole, besides the standard modules
/// (QtQuick3D's, a model's): the path of its register function as the
/// program names it, and the function, which the build runs on the Engine
/// the QML is compiled against.
#[derive(Clone, Copy)]
pub struct Crate {
    /// `ljos_quick3d::register`.
    pub path: &'static str,
    pub register: fn(&Engine),
}

impl fmt::Debug for Crate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.path)
    }
}

/// What a build keeps of the standard modules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registration {
    pub shake: Shake,
    /// The parts the program registers, by name, in the order the whole
    /// registration runs them: a type two parts register is then the one
    /// the whole registration gives.
    pub parts: Vec<&'static str>,
    /// The types of the parts left out, by module: what the program is
    /// told it left out when a value computed while it runs names one.
    pub left_out: BTreeMap<String, BTreeSet<String>>,
}

/// Why a build that shakes keeps a part it could have left out: what
/// outside the part asked for it. A part the build has only because of this
/// one is not outside it: the styles need the controls, and a program that
/// has no control has the styles because the controls bring them.
///
/// A part is linked whole, so one that a single type brings in costs the
/// program the code of all its types. That is right for a program that
/// names a control, and a mistake of the toolkit's when the type is one
/// other parts read (#2063): [`alone`](Self::alone) tells them apart from a
/// part that is used.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Link {
    /// The part's name (`controls::CONTROLS`).
    pub part: &'static str,
    /// Its types the program's QML names, or another part's types are built
    /// on or name in their QML: each once, under the first module that
    /// asked for it (`QtQuick.Application`).
    pub types: Vec<String>,
    /// The parts that need it, that it follows, or that load a file of its.
    pub parts: Vec<&'static str>,
    /// Its files a `--keep` pattern names.
    pub files: Vec<String>,
    /// How many types it registers, counting one of several modules once.
    pub registers: usize,
}

/// A part with fewer types than this is no news when only one of them is
/// used: the parts are cut that small on purpose.
const LARGE_PART: usize = 20;

/// How many of a part's reasons a line names before it counts the rest.
const REASONS_NAMED: usize = 8;

impl Link {
    /// The one type a large part is kept for, when nothing else asks for
    /// the part.
    pub fn alone(&self) -> Option<&str> {
        match self.types.as_slice() {
            [only]
                if self.parts.is_empty()
                    && self.files.is_empty()
                    && self.registers >= LARGE_PART =>
            {
                Some(only)
            }
            _ => None,
        }
    }
}

/// `links controls::CONTROLS for QtQuick.Application alone, of its 90
/// types`, or `links controls::DESIGN for Ljos.Design.Motion`.
impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "links {} for ", self.part)?;
        if let Some(only) = self.alone() {
            return write!(f, "{only} alone, of its {} types", self.registers);
        }
        let why: Vec<&str> = self
            .types
            .iter()
            .map(String::as_str)
            .chain(self.parts.iter().copied())
            .chain(self.files.iter().map(String::as_str))
            .collect();
        f.write_str(&why[..why.len().min(REASONS_NAMED)].join(", "))?;
        match why.len().saturating_sub(REASONS_NAMED) {
            0 => Ok(()),
            more => write!(f, " and {more} more"),
        }
    }
}

/// What asked for a part, as the closure finds it.
#[derive(Default)]
struct Asked {
    /// The types by their own name, each with the first module that named
    /// it, and by whom: `QtQuick.Window` and `Ljos.Ui.Window` are one type.
    types: BTreeMap<String, (String, AskedBy)>,
    parts: BTreeSet<&'static str>,
    files: BTreeSet<String>,
}

/// Who asked for a type: the program itself, or parts.
#[derive(Default)]
struct AskedBy {
    program: bool,
    parts: BTreeSet<&'static str>,
}

impl AskedBy {
    fn add(&mut self, from: &[&'static str]) {
        self.program |= from.is_empty();
        self.parts.extend(from);
    }

    fn is_one_of(&self, parts: &HashSet<&'static str>) -> bool {
        self.program || self.parts.iter().any(|part| parts.contains(part))
    }
}

/// The parts of `kept` a build would have without `part`: every program's,
/// and those the program or another such part asks for.
fn kept_without(
    part: &str,
    kept: &[&'static Part],
    asked: &HashMap<&'static str, Asked>,
) -> HashSet<&'static str> {
    let mut stay: HashSet<&'static str> = HashSet::new();
    loop {
        let before = stay.len();
        for other in kept.iter().filter(|other| other.name != part) {
            let wanted = asked.get(other.name).is_some_and(|why| {
                !why.files.is_empty()
                    || why.parts.iter().any(|by| stay.contains(by))
                    || why.types.values().any(|(_, by)| by.is_one_of(&stay))
            });
            if other.always || wanted {
                stay.insert(other.name);
            }
        }
        if stay.len() == before {
            return stay;
        }
    }
}

/// One piece of the closure: a type to keep, a library file to follow,
/// or a part to keep. A type and a file come with the parts whose types or
/// files asked for it, none of them for the program's own QML.
enum Work {
    Type(usize, Askers),
    File(String, Askers),
    Part(&'static str),
}

/// The parts a piece of work comes from.
type Askers = Rc<[&'static str]>;

/// What a build keeps: the parts its program registers, and the library
/// files those reach (`QtQuick/Controls/Basic/Button`), of which a shaken
/// build carries the styles'.
#[derive(Clone, Debug, Default)]
pub(crate) struct Closure {
    pub registration: Registration,
    /// Every library file reached, whichever part registers it. Empty
    /// for a build that does not shake: it carries every file.
    pub files: BTreeSet<String>,
    /// Why each part kept that is not every program's is kept, in the
    /// parts' order. Empty for a build that does not shake.
    pub links: Vec<Link>,
}

/// What `engine`'s parts a build of `reach` keeps when it shakes as
/// `shake`. `engine` has every part registered, in the program's order;
/// `keep` names more types (`QtQuick.Canvas`, `QtQuick.*`) and library
/// files (`QtQuick/Controls/Universal/*`), as `--keep` takes them, among
/// `keys`, the library files a pattern may name; each pair of `follows`
/// keeps its second part with its first.
///
/// A type is kept with the parts that register it. Kept with it are the
/// parts that register its bases and the type it attaches, under any
/// name, and, for a type written in QML, what its file reaches: a
/// control's file names the items it is drawn with. A part kept takes the
/// parts it needs and the files it loads. Of a control's style only the
/// file the QML names is followed: the style is chosen as the QML
/// compiles (`QtQuick.Controls.Basic.Button`), not as the program starts.
/// The files a control's code makes in its style, which no QML names
/// ([`MADE_IN_STYLE`](crate::registration::controls::MADE_IN_STYLE)),
/// are followed in each style the build carries files of, and Basic's.
pub(crate) fn closure(
    engine: &Engine,
    reach: &Reach,
    shake: Shake,
    keep: &[String],
    follows: &[(&str, &str)],
    keys: &[String],
    oracle: &AnyOracle,
) -> Closure {
    let parts = engine.registered_parts();
    if shake == Shake::None {
        return Closure {
            registration: Registration {
                shake,
                parts: parts.iter().map(|part| part.name).collect(),
                left_out: BTreeMap::new(),
            },
            files: BTreeSet::new(),
            links: Vec::new(),
        };
    }
    let types = engine.registered_types();
    let by_name: HashMap<&str, &'static Part> =
        parts.iter().map(|part| (part.name, *part)).collect();
    let index: HashMap<(&str, &str), usize> = types
        .iter()
        .enumerate()
        .map(|(i, ty)| ((ty.module.as_str(), ty.name.as_str()), i))
        .collect();

    let program: Askers = Rc::from([]);
    // A style's files that its controls' code makes are the controls' and
    // the styles' own.
    let controls: Askers = Rc::from([CONTROLS, STYLES]);
    let mut asked: HashMap<&'static str, Asked> = HashMap::new();
    let mut queue: VecDeque<Work> = VecDeque::new();
    for part in parts.iter().filter(|part| part.always) {
        queue.push_back(Work::Part(part.name));
    }
    for (module, names) in &reach.modules {
        match shake {
            Shake::Modules => queue.extend(
                types
                    .iter()
                    .enumerate()
                    .filter(|(_, ty)| &ty.module == module)
                    .map(|(i, _)| Work::Type(i, program.clone())),
            ),
            _ => queue.extend(
                names
                    .iter()
                    .filter_map(|name| index.get(&(module.as_str(), name.as_str())))
                    .map(|&i| Work::Type(i, program.clone())),
            ),
        }
    }
    for (i, ty) in types.iter().enumerate() {
        let named = format!("{}.{}", ty.module, ty.name);
        if keep.iter().any(|pattern| reach::matches(pattern, &named)) {
            queue.push_back(Work::Type(i, program.clone()));
        }
    }
    for key in keys {
        if keep.iter().any(|pattern| reach::matches(pattern, key)) {
            queue.push_back(Work::File(key.clone(), program.clone()));
        }
    }

    let mut kept: HashSet<&'static str> = HashSet::new();
    let mut wanted: HashSet<usize> = HashSet::new();
    let mut files: BTreeSet<String> = BTreeSet::new();
    loop {
        while let Some(work) = queue.pop_front() {
            match work {
                Work::Part(name) => {
                    // A part this build does not have (a feature left off)
                    // has nothing to keep.
                    let Some(&part) = by_name.get(name) else {
                        continue;
                    };
                    if !kept.insert(part.name) {
                        continue;
                    }
                    let following = follows
                        .iter()
                        .filter(|(first, _)| *first == part.name)
                        .filter_map(|(_, second)| by_name.get(second))
                        .map(|part| part.name);
                    for other in part.needs.iter().copied().chain(following) {
                        asked.entry(other).or_default().parts.insert(part.name);
                        queue.push_back(Work::Part(other));
                    }
                    let from: Askers = Rc::from([part.name]);
                    queue.extend(
                        part.loads
                            .iter()
                            .map(|&key| Work::File(key.to_owned(), from.clone())),
                    );
                }
                Work::Type(i, from) => {
                    let ty = &types[i];
                    for &owner in ty.owners.iter().filter(|owner| !from.contains(owner)) {
                        asked
                            .entry(owner)
                            .or_default()
                            .types
                            .entry(ty.name.clone())
                            .or_insert_with(|| {
                                (format!("{}.{}", ty.module, ty.name), AskedBy::default())
                            })
                            .1
                            .add(&from);
                    }
                    if !wanted.insert(i) {
                        continue;
                    }
                    let from: Askers = Rc::from(ty.owners.as_slice());
                    queue.extend(ty.owners.iter().map(|&owner| Work::Part(owner)));
                    if let Some(meta) = &ty.meta {
                        let described = described_with(meta);
                        queue.extend(
                            types
                                .iter()
                                .enumerate()
                                .filter(|(_, other)| {
                                    other.meta.as_ref().is_some_and(|other| {
                                        described.iter().any(|m| MetaRef::ptr_eq(m, other))
                                    })
                                })
                                .map(|(j, _)| Work::Type(j, from.clone())),
                        );
                    }
                    if let Some(file) = &ty.file {
                        queue.push_back(Work::File(file.clone(), from));
                    }
                }
                Work::File(key, from) => {
                    // The types of a module registered from the library
                    // under this file: a file a part loads by its key is
                    // kept with the parts that register it.
                    let owners: BTreeSet<&'static str> = types
                        .iter()
                        .filter(|ty| ty.file.as_deref() == Some(key.as_str()))
                        .flat_map(|ty| ty.owners.iter().copied())
                        .collect();
                    for &owner in owners.iter().filter(|owner| !from.contains(owner)) {
                        let asked = asked.entry(owner).or_default();
                        if from.is_empty() {
                            asked.files.insert(key.clone());
                        } else {
                            asked.parts.extend(from.iter().copied());
                        }
                    }
                    if files.contains(&key) {
                        continue;
                    }
                    let Some(compiled) = engine.library_compiled(&key) else {
                        continue;
                    };
                    files.insert(key.clone());
                    queue.extend(owners.iter().map(|&owner| Work::Part(owner)));
                    // What the file names is asked for by the parts it is a
                    // file of, whoever asked for the file.
                    let from = if owners.is_empty() {
                        from
                    } else {
                        owners.into_iter().collect()
                    };
                    let file = ReachFile {
                        key: &key,
                        compiled: &compiled,
                        source: None,
                    };
                    let found = reach::analyse(&[file], None, oracle).reach;
                    for (module, names) in &found.modules {
                        queue.extend(
                            names
                                .iter()
                                .filter_map(|name| index.get(&(module.as_str(), name.as_str())))
                                .map(|&i| Work::Type(i, from.clone())),
                        );
                    }
                    // A file of the library that names another by its key
                    // (`impl/Panel`) is not among the files the pass was
                    // given, so it is not found there: it is followed here.
                    for names in found.unresolved.values() {
                        queue.extend(
                            names
                                .iter()
                                .filter(|name| engine.library_compiled(name).is_some())
                                .map(|name| Work::File(name.clone(), from.clone())),
                        );
                    }
                }
            }
        }
        // What a control's code makes in its style, once the styles the
        // build carries files of are known; what those files reach in
        // turn is followed before the next look.
        let made: Vec<String> = made_in_style(&files, |key| engine.library_compiled(key).is_some())
            .into_iter()
            .filter(|key| !files.contains(key))
            .collect();
        if made.is_empty() {
            break;
        }
        queue.extend(
            made.into_iter()
                .map(|key| Work::File(key, controls.clone())),
        );
    }

    let style_keys: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut left_out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for ty in &types {
        // A type no part registered is every build's.
        let part_left_out =
            !ty.owners.is_empty() && !ty.owners.iter().any(|owner| kept.contains(owner));
        // A kept part registers of the style files only those carried: a
        // type of a style file not carried is left out with it.
        let file_left_out = ty
            .file
            .as_ref()
            .is_some_and(|file| !files.contains(file) && style_keys.contains(file.as_str()));
        if part_left_out || file_left_out {
            left_out
                .entry(ty.module.clone())
                .or_default()
                .insert(ty.name.clone());
        }
    }
    let kept_parts: Vec<&'static Part> = parts
        .iter()
        .copied()
        .filter(|part| kept.contains(part.name))
        .collect();
    let nobody = Asked::default();
    let links = kept_parts
        .iter()
        .filter(|part| !part.always)
        .map(|part| {
            let why = asked.get(part.name).unwrap_or(&nobody);
            let outside = kept_without(part.name, &kept_parts, &asked);
            let registered: HashSet<&str> = types
                .iter()
                .filter(|ty| ty.owners.contains(&part.name))
                .map(|ty| ty.name.as_str())
                .collect();
            Link {
                part: part.name,
                types: why
                    .types
                    .values()
                    .filter(|(_, by)| by.is_one_of(&outside))
                    .map(|(name, _)| name.clone())
                    .collect(),
                parts: why
                    .parts
                    .iter()
                    .copied()
                    .filter(|by| outside.contains(by))
                    .collect(),
                files: why.files.iter().cloned().collect(),
                registers: registered.len(),
            }
        })
        .collect();
    Closure {
        registration: Registration {
            shake,
            parts: parts
                .iter()
                .map(|part| part.name)
                .filter(|name| kept.contains(name))
                .collect(),
            left_out,
        },
        files,
        links,
    }
}

/// The directory of Basic's files, which a control's code makes a file
/// in when the style it is drawn in has none of it.
const BASIC_DIRECTORY: &str = "QtQuick/Controls/Basic";

/// Whether `dir` holds the files of a style a control is drawn in, as
/// `ljos_controls` tells a control's style from its file: a directory of
/// `QtQuick/Controls`, Ljós's own `Ljos/Controls`, or a style of Ljós's
/// dialect (`Ljos/Controls/Material`); not the `impl` directories of the
/// parts, nor `Ljos/Controls/Basic`, which holds only the twins of
/// Basic's controls.
fn is_style_directory(dir: &str) -> bool {
    let named = |rest: &str| !rest.is_empty() && !rest.contains('/') && rest != "impl";
    dir.strip_prefix("QtQuick/Controls/").is_some_and(named)
        || dir == "Ljos/Controls"
        || dir
            .strip_prefix("Ljos/Controls/")
            .is_some_and(|rest| named(rest) && rest != "Basic")
}

/// The files a control's code makes in its style that `files` call for:
/// for each file of `files` a control of
/// [`MADE_IN_STYLE`](crate::registration::controls::MADE_IN_STYLE) is
/// drawn with, the files it makes in each style directory `files` has,
/// and in Basic's (where a tool tip on an item no style draws is made),
/// each the style's own when `has` it, else Basic's.
fn made_in_style(files: &BTreeSet<String>, has: impl Fn(&str) -> bool) -> BTreeSet<String> {
    // A fn, not a closure: a closure's return cannot borrow from its
    // elided parameter (rust-lang/rust#58052).
    fn in_style(key: &str) -> Option<(&str, &str)> {
        key.rsplit_once('/')
            .filter(|(dir, _)| is_style_directory(dir))
    }
    let mut dirs: BTreeSet<&str> = files
        .iter()
        .filter_map(|key| in_style(key))
        .map(|(dir, _)| dir)
        .collect();
    dirs.insert(BASIC_DIRECTORY);
    let mut made = BTreeSet::new();
    for (control, makes) in crate::registration::controls::MADE_IN_STYLE {
        let drawn = files
            .iter()
            .any(|key| in_style(key).is_some_and(|(_, name)| name == *control));
        if !drawn {
            continue;
        }
        for name in *makes {
            for dir in &dirs {
                let own = format!("{dir}/{name}");
                if has(&own) {
                    made.insert(own);
                } else {
                    made.insert(format!("{BASIC_DIRECTORY}/{name}"));
                }
            }
        }
    }
    made
}

/// The bases of `meta` and the types it and they attach: what an object
/// of it is made of besides its own description, whichever part registers
/// each. Not `meta` itself: a type registered under two modules
/// (`QtQuick.Rectangle`, `Ljos.Ui.Rectangle`) is kept under the one the
/// QML names.
fn described_with(meta: &MetaRef) -> Vec<MetaRef> {
    let mut out = Vec::new();
    if let Some(attached) = meta.attached {
        out.push(attached());
    }
    let mut at = meta.base.clone();
    while let Some(base) = at {
        if let Some(attached) = base.attached {
            out.push(attached());
        }
        at = base.base.clone();
        out.push(base);
    }
    out
}

impl Registration {
    /// The table [`Engine::set_shaken`] takes: a line for each module, its
    /// name, a tab and the names of its types left out.
    pub fn left_out_table(&self) -> String {
        let mut table = String::new();
        for (module, names) in &self.left_out {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let _ = writeln!(table, "{module}\t{}", names.join(","));
        }
        table
    }

    /// `modules.rs`: a `register` function that registers the parts kept,
    /// then each of `crates`, and, in a shaken build, tells the Engine what
    /// was left out. A part is named by its path under
    /// [`crate::registration`].
    pub fn modules_rs(&self, crates: &[Crate]) -> String {
        self.modules_rs_with(crates, None, None)
    }

    /// [`modules_rs`](Self::modules_rs), registering the controls and
    /// their styles from `packs`, the style files a shaken build carries,
    /// in place of `controls::CONTROLS` and `styles::STYLES`: the program
    /// then names neither crate's whole pack. `compiled` is the Rust the
    /// build wrote for what the program carries (`ljos_aot::assemble`), a
    /// module of the file, registered with the parts.
    pub(crate) fn modules_rs_with(
        &self,
        crates: &[Crate],
        packs: Option<&Packs>,
        compiled: Option<&str>,
    ) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "// Written by `ljos::build` from what the program's QML reaches \
             (--shake {}):\n\
             // the parts of the standard modules the program keeps, then the crates it\n\
             // registers whole. The build writes it again; edit the QML or the build.\n",
            self.shake
        );
        out.push_str("/// Registers the modules the program keeps.\n");
        out.push_str("pub fn register(engine: &::ljos::Engine) {\n");
        for part in &self.parts {
            match (*part, packs) {
                (CONTROLS, Some(packs)) => write_built(&mut out, packs),
                (STYLES, Some(_)) => out
                    .push_str("    engine.register_part(&::ljos::registration::styles::BUILT);\n"),
                _ => {
                    let _ = writeln!(
                        out,
                        "    engine.register_part(&::ljos::registration::{part});"
                    );
                }
            }
        }
        for krate in crates {
            let _ = writeln!(out, "    {}(engine);", krate.path);
        }
        if compiled.is_some() {
            // Refused only after a file of these has run without its Rust.
            out.push_str(
                "    engine\n\
                 \x20       .register_compiled(compiled::COMPILED)\n\
                 \x20       .expect(\"the modules are registered before any file loads\");\n",
            );
        }
        if self.shake != Shake::None {
            let _ = writeln!(out, "    engine.set_shaken({:?});", self.left_out_table());
        } else if self.parts.is_empty() && crates.is_empty() {
            out.push_str("    let _ = engine;\n");
        }
        out.push_str("}\n");
        if let Some(compiled) = compiled {
            let _ = write!(
                out,
                "\n/// What this program runs as Rust in place of the JS engine.\n\
                 mod compiled {{\n{compiled}}}\n"
            );
        }
        out
    }
}

/// The controls' part, as [`Registration::modules_rs_with`] names it.
pub(crate) const CONTROLS: &str = "controls::CONTROLS";
/// The styles' part, as [`Registration::modules_rs_with`] names it.
pub(crate) const STYLES: &str = "styles::STYLES";

/// The registration of the controls from a shaken build's packs, which
/// the program embeds by their absolute paths: `modules.rs` is included
/// from wherever the program keeps it.
fn write_built(out: &mut String, packs: &Packs) {
    let style = packs.style.as_ref().map_or("", |style| style.name.as_str());
    let styles: Vec<String> = packs.styles.iter().map(|s| format!("{s:?}")).collect();
    let path = |path: &std::path::Path| format!("{:?}", path.to_string_lossy());
    let _ = write!(
        out,
        "    ::ljos::registration::controls::register_built(\n\
         \x20       engine,\n\
         \x20       ::ljos::registration::controls::Built {{\n\
         \x20           style: {style:?},\n\
         \x20           styles: &[{styles}],\n\
         \x20           pack: include_bytes!({controls}),\n\
         \x20           styles_pack: include_bytes!({styles_pack}),\n\
         \x20       }},\n\
         \x20   );\n",
        styles = styles.join(", "),
        controls = path(&packs.controls),
        styles_pack = path(&packs.styles_pack),
    );
}

#[cfg(test)]
mod tests {
    use ljos_engine::{Component, ComponentAttached, QtObject, Timer};

    use super::*;
    use crate::build::EngineOracle;

    fn make(engine: &Engine) {
        engine.register_module(ljos_engine::module!("Test.Make" 1.0 => [Component]));
    }
    fn base(engine: &Engine) {
        engine.register_module(ljos_engine::module!("Test.Base" 1.0 => [QtObject]));
    }
    fn attached(engine: &Engine) {
        engine.register_module(ljos_engine::module!("Test.Attached" 1.0 => [ComponentAttached]));
    }
    fn other(engine: &Engine) {
        engine.register_module(ljos_engine::module!("Test.Other" 1.0 => [Timer]));
    }
    fn always(engine: &Engine) {
        engine.register_module(ljos_engine::module!("Test.Always" 1.0 => [Timer]));
    }
    fn nothing(_: &Engine) {}

    static MAKE: Part = Part::new("test::MAKE", make);
    static BASE: Part = Part::new("test::BASE", base);
    static ATTACHED: Part = Part::new("test::ATTACHED", attached);
    static OTHER: Part = Part::new("test::OTHER", other);
    static ALWAYS: Part = Part::new("test::ALWAYS", always).always();
    static NEEDED: Part = Part::new("test::NEEDED", nothing);
    static NEEDS: Part = Part::new("test::NEEDS", nothing).needs(&["test::NEEDED"]);
    static FOLLOWER: Part = Part::new("test::FOLLOWER", nothing);

    fn engine() -> Engine {
        let engine = Engine::new();
        for part in [
            &ALWAYS, &MAKE, &BASE, &ATTACHED, &OTHER, &NEEDED, &NEEDS, &FOLLOWER,
        ] {
            engine.register_part(part);
        }
        engine
    }

    fn reaching(types: &[(&str, &str)]) -> Reach {
        let mut reach = Reach::default();
        for (module, name) in types {
            reach
                .modules
                .entry((*module).to_owned())
                .or_default()
                .insert((*name).to_owned());
        }
        reach
    }

    fn kept(engine: &Engine, reach: &Reach, shake: Shake, keep: &[&str]) -> Registration {
        let keep: Vec<String> = keep.iter().map(|k| (*k).to_owned()).collect();
        let follows = [("test::NEEDS", "test::FOLLOWER")];
        let oracle = EngineOracle::from_engine(engine);
        closure(engine, reach, shake, &keep, &follows, &[], &oracle.into()).registration
    }

    // Every test type is a `QtObject`: what reaches one keeps `BASE`.

    #[test]
    fn a_type_keeps_the_parts_of_its_bases_and_of_what_it_attaches() {
        let engine = engine();
        let shaken = kept(
            &engine,
            &reaching(&[("Test.Make", "Component")]),
            Shake::Types,
            &[],
        );
        assert_eq!(
            shaken.parts,
            ["test::ALWAYS", "test::MAKE", "test::BASE", "test::ATTACHED"]
        );
        let left: Vec<(&str, Vec<&str>)> = shaken
            .left_out
            .iter()
            .map(|(m, n)| (m.as_str(), n.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(left, [("Test.Other", vec!["Timer"])]);
        assert_eq!(shaken.left_out_table(), "Test.Other\tTimer\n");
    }

    #[test]
    fn a_part_keeps_what_it_needs_and_what_follows_it() {
        let engine = engine();
        let mut reach = reaching(&[]);
        let shaken = kept(&engine, &reach, Shake::Types, &["test::NEEDS"]);
        // A keep pattern names types, not parts: nothing is kept for it.
        assert_eq!(shaken.parts, ["test::ALWAYS"]);
        reach = reaching(&[("Test.Other", "Timer")]);
        let shaken = kept(&engine, &reach, Shake::Types, &[]);
        // Not `test::ALWAYS`'s `Timer` either: the type is kept under the
        // module the QML names.
        assert_eq!(shaken.parts, ["test::ALWAYS", "test::BASE", "test::OTHER"]);
        static WANTS: Part = Part::new("test::WANTS", other).needs(&["test::NEEDS", "test::GONE"]);
        let engine = engine_with(&WANTS);
        let shaken = kept(&engine, &reach, Shake::Types, &[]);
        assert!(shaken.parts.contains(&"test::NEEDS"));
        assert!(shaken.parts.contains(&"test::NEEDED"));
        assert!(shaken.parts.contains(&"test::FOLLOWER"));
        // A part this build does not have is not written.
        assert!(!shaken.parts.contains(&"test::GONE"));
    }

    fn links(engine: &Engine, reach: &Reach, keep: &[&str]) -> Vec<String> {
        let keep: Vec<String> = keep.iter().map(|k| (*k).to_owned()).collect();
        let follows = [("test::NEEDS", "test::FOLLOWER")];
        let oracle = EngineOracle::from_engine(engine);
        closure(
            engine,
            reach,
            Shake::Types,
            &keep,
            &follows,
            &[],
            &oracle.into(),
        )
        .links
        .iter()
        .map(Link::to_string)
        .collect()
    }

    #[test]
    fn a_part_kept_says_which_type_or_part_outside_it_asked() {
        // The program's own QML, a base and an attached type.
        assert_eq!(
            links(&engine(), &reaching(&[("Test.Make", "Component")]), &[]),
            [
                "links test::MAKE for Test.Make.Component",
                "links test::BASE for Test.Base.QtObject",
                "links test::ATTACHED for Test.Attached.ComponentAttached",
            ]
        );
        // What a part needs, and what follows it; what every program has
        // is nobody's to answer for.
        static WANTS: Part = Part::new("test::WANTS", other).needs(&["test::NEEDS"]);
        assert_eq!(
            links(&engine_with(&WANTS), &reaching(&[]), &["Test.Other.Timer"]),
            [
                "links test::WANTS for Test.Other.Timer",
                "links test::NEEDED for test::NEEDS",
                "links test::NEEDS for test::WANTS",
                "links test::FOLLOWER for test::NEEDS",
            ]
        );
    }

    /// The controls and the styles: the one brings the other, which needs
    /// it back, and is no reason to have it.
    #[test]
    fn a_part_that_is_there_for_another_is_no_reason_to_link_it() {
        static WANTS: Part = Part::new("test::WANTS", other).needs(&["test::NEEDS"]);
        static BACK: Part = Part::new("test::FOLLOWER", nothing).needs(&["test::WANTS"]);
        let engine = Engine::new();
        for part in [&ALWAYS, &WANTS, &NEEDED, &NEEDS, &BACK] {
            engine.register_part(part);
        }
        assert_eq!(
            links(&engine, &reaching(&[]), &["Test.Other.Timer"]),
            [
                "links test::WANTS for Test.Other.Timer",
                "links test::NEEDED for test::NEEDS",
                "links test::NEEDS for test::WANTS",
                "links test::FOLLOWER for test::NEEDS",
            ]
        );
    }

    #[test]
    fn a_large_part_kept_for_one_type_is_said_to_be() {
        let link = |types: &[&str], parts: &[&'static str], registers| Link {
            part: "test::MAKE",
            types: types.iter().map(|t| (*t).to_owned()).collect(),
            parts: parts.to_vec(),
            files: Vec::new(),
            registers,
        };
        let one = link(&["Test.A"], &[], 90);
        assert_eq!(one.alone(), Some("Test.A"));
        assert_eq!(
            one.to_string(),
            "links test::MAKE for Test.A alone, of its 90 types"
        );
        // A second type, a part that needs it, and a small part are the
        // part being used.
        assert_eq!(link(&["Test.A", "Test.B"], &[], 90).alone(), None);
        assert_eq!(link(&["Test.A"], &["test::NEEDS"], 90).alone(), None);
        assert_eq!(link(&["Test.A"], &[], 3).alone(), None);
        let names: Vec<String> = (0..11).map(|n| format!("Test.T{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        assert!(
            link(&names, &[], 90)
                .to_string()
                .ends_with("Test.T6, Test.T7 and 3 more")
        );
    }

    fn engine_with(part: &'static Part) -> Engine {
        let engine = Engine::new();
        engine.register_part(&ALWAYS);
        engine.register_part(part);
        for part in [&NEEDED, &NEEDS, &FOLLOWER] {
            engine.register_part(part);
        }
        engine
    }

    #[test]
    fn modules_keep_every_type_of_a_module_reached_and_keep_patterns_add_types() {
        let engine = engine();
        let reach = reaching(&[("Test.Always", "Timer")]);
        let types = kept(&engine, &reach, Shake::Types, &[]);
        assert_eq!(types.parts, ["test::ALWAYS", "test::BASE"]);
        let reach = reaching(&[("Test.Make", "Nothing")]);
        let modules = kept(&engine, &reach, Shake::Modules, &[]);
        assert!(modules.parts.contains(&"test::MAKE"));
        let types = kept(&engine, &reach, Shake::Types, &[]);
        assert!(!types.parts.contains(&"test::MAKE"));
        let keeping = kept(&engine, &reaching(&[]), Shake::Types, &["Test.Oth*"]);
        assert_eq!(keeping.parts, ["test::ALWAYS", "test::BASE", "test::OTHER"]);
    }

    #[test]
    fn none_keeps_every_part_and_leaves_nothing_out() {
        let engine = engine();
        let all = kept(&engine, &reaching(&[]), Shake::None, &[]);
        let names: Vec<&str> = engine.registered_parts().iter().map(|p| p.name).collect();
        assert_eq!(all.parts, names);
        assert!(all.left_out.is_empty());
        let rs = all.modules_rs(&[]);
        assert!(rs.contains("(--shake none)"), "{rs}");
        assert!(rs.contains("    engine.register_part(&::ljos::registration::test::MAKE);\n"));
        assert!(!rs.contains("set_shaken"), "{rs}");
    }

    #[test]
    fn the_generated_registration_names_the_parts_then_the_crates_then_what_is_left_out() {
        let shaken = Registration {
            shake: Shake::Types,
            parts: vec!["quick::QUICK", "quick::LAYOUTS"],
            left_out: BTreeMap::from([(
                "QtQuick".to_owned(),
                BTreeSet::from(["Canvas".to_owned(), "ShaderEffect".to_owned()]),
            )]),
        };
        let crates = [Crate {
            path: "ljos_quick3d::register",
            register: nothing,
        }];
        let rs = shaken.modules_rs(&crates);
        let body = rs
            .split_once("pub fn register(engine: &::ljos::Engine) {\n")
            .unwrap()
            .1;
        assert_eq!(
            body,
            "    engine.register_part(&::ljos::registration::quick::QUICK);\n\
             \x20   engine.register_part(&::ljos::registration::quick::LAYOUTS);\n\
             \x20   ljos_quick3d::register(engine);\n\
             \x20   engine.set_shaken(\"QtQuick\\tCanvas,ShaderEffect\\n\");\n\
             }\n"
        );
        assert!(rs.contains("(--shake types)"));
        assert!(rs.lines().all(|line| line.len() <= 100), "{rs}");
        assert_eq!(format!("{:?}", crates[0]), "ljos_quick3d::register");
        let empty = Registration::default().modules_rs(&[]);
        assert!(empty.contains("    let _ = engine;\n"), "{empty}");
    }

    #[test]
    fn a_shaken_build_registers_the_controls_from_its_own_packs() {
        let shaken = Registration {
            shake: Shake::Types,
            parts: vec!["quick::QUICK", CONTROLS, "controls::DESIGN", STYLES],
            left_out: BTreeMap::new(),
        };
        let packs = Packs {
            style: super::super::styles::style_of(
                &reaching(&[("QtQuick.Controls.Material", "Button")]),
                ljos_compiler::controls_style(
                    |name| (name == "QT_QUICK_CONTROLS_STYLE").then(|| "Material".to_owned()),
                    |_| None,
                ),
            ),
            styles: vec!["Material".to_owned(), "Basic".to_owned()],
            controls: "/out/style.pack".into(),
            styles_pack: "/out/styles.pack".into(),
        };
        let rs = shaken.modules_rs_with(&[], Some(&packs), None);
        let body = rs
            .split_once("pub fn register(engine: &::ljos::Engine) {\n")
            .unwrap()
            .1;
        assert_eq!(
            body,
            "    engine.register_part(&::ljos::registration::quick::QUICK);\n\
             \x20   ::ljos::registration::controls::register_built(\n\
             \x20       engine,\n\
             \x20       ::ljos::registration::controls::Built {\n\
             \x20           style: \"Material\",\n\
             \x20           styles: &[\"Material\", \"Basic\"],\n\
             \x20           pack: include_bytes!(\"/out/style.pack\"),\n\
             \x20           styles_pack: include_bytes!(\"/out/styles.pack\"),\n\
             \x20       },\n\
             \x20   );\n\
             \x20   engine.register_part(&::ljos::registration::controls::DESIGN);\n\
             \x20   engine.register_part(&::ljos::registration::styles::BUILT);\n\
             \x20   engine.set_shaken(\"\");\n\
             }\n"
        );
        // Without packs the parts are named as they are.
        let plain = shaken.modules_rs(&[]);
        assert!(
            plain.contains("registration::controls::CONTROLS);"),
            "{plain}"
        );
        assert!(plain.contains("registration::styles::STYLES);"), "{plain}");
    }

    #[test]
    fn the_rust_a_build_wrote_is_registered_and_carried() {
        let shaken = Registration {
            shake: Shake::Types,
            parts: vec!["quick::QUICK"],
            left_out: BTreeMap::new(),
        };
        let rs = shaken.modules_rs_with(&[], None, Some("pub static COMPILED: &[u8] = &[];\n"));
        let (register, module) = rs.split_once("\nmod compiled {\n").expect("its module");
        assert!(
            register.contains(
                "    engine\n\
                 \x20       .register_compiled(compiled::COMPILED)\n"
            ),
            "{rs}"
        );
        assert_eq!(module, "pub static COMPILED: &[u8] = &[];\n}\n");
        assert!(!shaken.modules_rs(&[]).contains("compiled"));
    }

    #[test]
    fn shake_is_named_as_the_flag_takes_it() {
        for shake in [Shake::None, Shake::Modules, Shake::Types] {
            assert_eq!(Shake::parse(shake.name()), Some(shake));
            assert_eq!(shake.to_string(), shake.name());
        }
        assert_eq!(Shake::parse("all"), None);
        assert_eq!(Shake::default(), Shake::None);
    }

    /// The toolkit's own registration, as a program has it.
    mod standard {
        use super::super::*;
        use crate::build::EngineOracle;

        fn carried(reach: &[(&str, &str)], shake: Shake, keep: &[&str]) -> Closure {
            let engine = crate::engine();
            let reach = super::reaching(reach);
            let keep: Vec<String> = keep.iter().map(|k| (*k).to_owned()).collect();
            let oracle = EngineOracle::from_engine(&engine);
            closure(
                &engine,
                &reach,
                shake,
                &keep,
                crate::registration::FOLLOWS,
                &crate::build::styles::keys(),
                &AnyOracle::from(&oracle),
            )
        }

        fn kept(reach: &[(&str, &str)], shake: Shake, keep: &[&str]) -> Registration {
            carried(reach, shake, keep).registration
        }

        fn carries(closure: &Closure, key: &str) -> bool {
            closure.files.contains(key)
        }

        fn carries_under(closure: &Closure, dir: &str) -> bool {
            closure.files.iter().any(|key| key.starts_with(dir))
        }

        fn has(shaken: &Registration, part: &str) -> bool {
            shaken.parts.contains(&part)
        }

        fn left_out(shaken: &Registration, module: &str, name: &str) -> bool {
            shaken
                .left_out
                .get(module)
                .is_some_and(|names| names.contains(name))
        }

        #[test]
        fn a_window_with_a_rectangle_leaves_the_canvas_and_the_views_out() {
            let shaken = kept(
                &[("QtQuick", "Item"), ("QtQuick", "Rectangle")],
                Shake::Types,
                &[],
            );
            assert!(has(&shaken, "quick::QUICK"));
            assert!(!has(&shaken, "quick::CANVAS"), "{:?}", shaken.parts);
            assert!(!has(&shaken, "quick::VIEWS"), "{:?}", shaken.parts);
            assert!(left_out(&shaken, "QtQuick", "Canvas"));
            assert!(left_out(&shaken, "QtQuick", "ListView"));
            assert!(!left_out(&shaken, "QtQuick", "Rectangle"));
            let rs = shaken.modules_rs(&[]);
            assert!(rs.contains("engine.register_part(&::ljos::registration::quick::QUICK);"));
            assert!(rs.contains("engine.set_shaken(\""), "{rs}");
        }

        #[test]
        fn modules_keep_the_whole_of_a_module_reached() {
            let shaken = kept(&[("QtQuick", "Item")], Shake::Modules, &[]);
            assert!(has(&shaken, "quick::CANVAS"));
            assert!(has(&shaken, "quick::VIEWS"));
            assert!(!left_out(&shaken, "QtQuick", "Canvas"));
        }

        #[test]
        fn a_view_keeps_what_it_is_flicked_by() {
            let shaken = kept(&[("QtQuick", "ListView")], Shake::Types, &[]);
            assert!(has(&shaken, "quick::VIEWS"));
            assert!(has(&shaken, "quick::FLICKABLE"));
        }

        #[test]
        fn an_attached_type_and_a_singleton_keep_their_parts() {
            let shaken = kept(
                &[("QtQuick.Layouts", "Layout"), ("QtCore", "StandardPaths")],
                Shake::Types,
                &[],
            );
            assert!(has(&shaken, "quick::LAYOUTS"), "{:?}", shaken.parts);
            assert!(has(&shaken, "platform::CORE"), "{:?}", shaken.parts);
            assert!(!left_out(&shaken, "QtCore", "StandardPaths"));
        }

        #[test]
        fn a_control_keeps_the_controls_with_their_styles() {
            let shaken = kept(&[("QtQuick.Controls", "Button")], Shake::Types, &[]);
            assert!(has(&shaken, "controls::CONTROLS"));
            assert!(has(&shaken, "styles::STYLES"));
            let plain = kept(&[("QtQuick", "Item")], Shake::Types, &[]);
            assert!(!has(&plain, "controls::CONTROLS"));
            assert!(!has(&plain, "styles::STYLES"));
        }

        /// The window, the screen and the application are read by programs
        /// with no control, and by the toolkit's own QML (#2063): none of
        /// them brings the controls.
        #[test]
        fn what_a_program_reads_of_its_window_and_itself_keeps_no_control() {
            for (module, name) in [
                ("QtQuick", "Window"),
                ("QtQuick.Window", "Window"),
                ("Ljos.Ui", "Window"),
                ("QtQuick", "WindowContainer"),
                ("QtQuick", "Screen"),
                ("Ljos.Ui", "Screen"),
                ("QtQuick", "Application"),
                ("Ljos.Ui", "Application"),
                ("Ljos.Design", "Motion"),
                ("Ljos.Platform.Menus", "MenuBar"),
            ] {
                let shaken = kept(&[(module, name)], Shake::Types, &[]);
                assert!(!left_out(&shaken, module, name), "{module}.{name}");
                assert!(
                    has(&shaken, "controls::WINDOW")
                        && !has(&shaken, "controls::CONTROLS")
                        && !has(&shaken, "styles::STYLES"),
                    "{module}.{name}: {:?}",
                    shaken.parts
                );
            }
        }

        /// Every type of every module a program names on its own: a type
        /// that is no control and brings all of them is one to move to a
        /// part of its own. The list is what is known and meant.
        #[test]
        fn no_type_outside_the_controls_brings_them_but_those_that_draw_with_them() {
            let engine = crate::engine();
            let oracle = EngineOracle::from_engine(&engine);
            let keys = crate::build::styles::keys();
            let mut brought = BTreeSet::new();
            for ty in engine.registered_types() {
                if ty.owners.is_empty()
                    || ty.owners.contains(&CONTROLS)
                    || ty.owners.contains(&STYLES)
                {
                    continue;
                }
                let reach = super::reaching(&[(&ty.module, &ty.name)]);
                let closure = closure(
                    &engine,
                    &reach,
                    Shake::Types,
                    &[],
                    crate::registration::FOLLOWS,
                    &keys,
                    &AnyOracle::from(&oracle),
                );
                if has(&closure.registration, CONTROLS) {
                    brought.insert(format!("{}.{}", ty.module, ty.name));
                }
            }
            let brought: Vec<&str> = brought.iter().map(String::as_str).collect();
            assert_eq!(brought, BRING_THE_CONTROLS);
        }

        /// The motions are of a popup's opening and closing, and read
        /// `Popup.Center`; a dialog the system has none of is drawn with
        /// the controls.
        const BRING_THE_CONTROLS: &[&str] = &[
            "Ljos.Design.EnterTransition",
            "Ljos.Design.ExitTransition",
            "QtQuick.Dialogs.ColorDialog",
            "QtQuick.Dialogs.FileDialog",
            "QtQuick.Dialogs.FolderDialog",
            "QtQuick.Dialogs.FontDialog",
            "QtQuick.Dialogs.MessageDialog",
        ];

        /// Each part kept that is not every program's says why.
        #[test]
        fn a_program_s_links_are_the_parts_it_could_have_left_out() {
            let shaken = carried(
                &[("QtQuick.Controls", "Button"), ("Ljos.Design", "Motion")],
                Shake::Types,
                &[],
            );
            let lines: Vec<String> = shaken.links.iter().map(Link::to_string).collect();
            for line in [
                "links controls::DESIGN for Ljos.Design.Motion",
                "links styles::STYLES for ",
            ] {
                assert!(lines.iter().any(|l| l.starts_with(line)), "{lines:#?}");
            }
            let controls = shaken.links.iter().find(|l| l.part == CONTROLS);
            assert_eq!(
                controls.and_then(Link::alone),
                Some("QtQuick.Controls.Button"),
                "{lines:#?}"
            );
            let always: Vec<&str> = crate::engine()
                .registered_parts()
                .iter()
                .filter(|part| part.always)
                .map(|part| part.name)
                .collect();
            let said: Vec<&str> = shaken.links.iter().map(|link| link.part).collect();
            let kept: Vec<&str> = shaken
                .registration
                .parts
                .iter()
                .copied()
                .filter(|part| !always.contains(part))
                .collect();
            assert_eq!(said, kept);
            assert!(
                shaken
                    .links
                    .iter()
                    .all(|l| !l.types.is_empty() || !l.parts.is_empty()),
                "{lines:#?}"
            );
            assert!(carried(&[], Shake::None, &[]).links.is_empty());
        }

        /// The toolkit's Rust makes them by name: whatever they need, a
        /// program with any part of the module needs.
        #[test]
        fn one_name_of_the_design_module_brings_every_singleton_of_it() {
            let shaken = carried(&[("Ljos.Design", "Motion")], Shake::Types, &[]);
            for singleton in [
                "Colors",
                "Corners",
                "Materials",
                "Motion",
                "Spacing",
                "Typography",
            ] {
                let key = format!("Ljos/Design/{singleton}");
                assert!(carries(&shaken, &key), "{key}: {:?}", shaken.files);
            }
            assert!(!carries(&shaken, "Ljos/Design/EnterTransition"));
            assert!(!has(&shaken.registration, CONTROLS));
        }

        #[test]
        fn a_button_in_basic_carries_basic_s_files_it_reaches_and_no_other_style() {
            let shaken = carried(
                &[
                    ("QtQuick.Controls.Basic", "ApplicationWindow"),
                    ("QtQuick.Controls.Basic", "Button"),
                ],
                Shake::Types,
                &[],
            );
            assert!(carries(&shaken, "QtQuick/Controls/Basic/Button"));
            assert!(carries(&shaken, "QtQuick/Controls/Basic/ApplicationWindow"));
            assert!(!carries(&shaken, "QtQuick/Controls/Basic/Slider"));
            for other in [
                "QtQuick/Controls/Fusion/",
                "QtQuick/Controls/Material/",
                "QtQuick/Controls/Universal/",
                "QtQuick/Controls/macOS/",
                "Ljos/Controls/",
            ] {
                assert!(
                    !carries_under(&shaken, other),
                    "{other}: {:?}",
                    shaken.files
                );
            }
            // What it does not carry it is told it left out.
            assert!(left_out(
                &shaken.registration,
                "QtQuick.Controls.Basic",
                "Slider"
            ));
            assert!(!left_out(
                &shaken.registration,
                "QtQuick.Controls.Basic",
                "Button"
            ));
            // Ljós's design module and Design Studio's are not reached.
            assert!(!has(&shaken.registration, "controls::DESIGN"));
            assert!(!has(&shaken.registration, "controls::STUDIO"));
        }

        #[test]
        fn a_style_s_own_parts_are_followed_and_only_those_reached() {
            let shaken = carried(&[("QtQuick.Controls.Fusion", "Button")], Shake::Types, &[]);
            assert!(carries(&shaken, "QtQuick/Controls/Fusion/Button"));
            assert!(
                carries(&shaken, "QtQuick/Controls/Fusion/impl/ButtonPanel"),
                "{:?}",
                shaken.files
            );
            assert!(!carries(
                &shaken,
                "QtQuick/Controls/Fusion/impl/SliderGroove"
            ));
            assert!(!carries_under(&shaken, "QtQuick/Controls/Material/"));
        }

        #[test]
        fn a_style_s_fallback_draws_what_it_has_no_file_of() {
            let shaken = carried(
                &[
                    ("QtQuick.Controls.Material", "Button"),
                    ("QtQuick.Controls.Material", "Label"),
                ],
                Shake::Types,
                &[],
            );
            assert!(carries(&shaken, "QtQuick/Controls/Material/Button"));
            // The file each name is registered with, the style's own or
            // its fallback's, is the one carried.
            let engine = crate::engine();
            let label = engine
                .registered_types()
                .into_iter()
                .find(|t| t.module == "QtQuick.Controls.Material" && t.name == "Label")
                .and_then(|t| t.file)
                .expect("Material has a Label");
            assert!(carries(&shaken, &label), "{label}: {:?}", shaken.files);
            assert!(!carries_under(&shaken, "QtQuick/Controls/Fusion/"));
            assert!(!carries_under(&shaken, "QtQuick/Controls/Universal/"));
        }

        #[test]
        fn a_text_field_carries_the_edit_menu_its_code_makes() {
            let shaken = carried(
                &[("QtQuick.Controls.Basic", "TextField")],
                Shake::Types,
                &[],
            );
            for made in ["Menu", "MenuItem", "MenuSeparator"] {
                let key = format!("QtQuick/Controls/Basic/{made}");
                assert!(carries(&shaken, &key), "{key}: {:?}", shaken.files);
            }
            let plain = carried(&[("QtQuick.Controls.Basic", "Button")], Shake::Types, &[]);
            assert!(!carries(&plain, "QtQuick/Controls/Basic/Menu"));
        }

        #[test]
        fn ljos_s_controls_carry_none_of_qt_s_styles() {
            let shaken = carried(&[("Ljos.Controls", "Button")], Shake::Types, &[]);
            assert!(
                carries(&shaken, "Ljos/Controls/Button"),
                "{:?}",
                shaken.files
            );
            assert!(
                !carries_under(&shaken, "QtQuick/Controls/"),
                "{:?}",
                shaken.files
            );
        }

        #[test]
        fn a_kept_style_carries_its_files_whatever_reaches_them() {
            let shaken = carried(
                &[("QtQuick.Controls.Basic", "Button")],
                Shake::Types,
                &["QtQuick/Controls/Universal/*"],
            );
            assert!(carries(&shaken, "QtQuick/Controls/Universal/Button"));
            assert!(carries(&shaken, "QtQuick/Controls/Universal/Slider"));
            assert!(!carries_under(&shaken, "QtQuick/Controls/Material/"));
        }

        #[test]
        fn a_build_that_does_not_shake_names_no_file_it_leaves_out() {
            let all = carried(&[("QtQuick.Controls.Basic", "Button")], Shake::None, &[]);
            assert!(all.files.is_empty());
            assert!(all.registration.left_out.is_empty());
            assert!(has(&all.registration, "controls::DESIGN"));
            assert!(has(&all.registration, "controls::STUDIO"));
        }

        #[test]
        fn a_dialog_keeps_what_its_drawn_popup_reaches() {
            let shaken = kept(&[("QtQuick.Dialogs", "ColorDialog")], Shake::Types, &[]);
            assert!(has(&shaken, "platform::DIALOGS"));
            assert!(has(&shaken, "controls::CONTROLS"), "{:?}", shaken.parts);
        }

        #[test]
        fn a_keep_pattern_keeps_a_type_nothing_names() {
            let shaken = kept(&[("QtQuick", "Item")], Shake::Types, &["QtQuick.Canvas"]);
            assert!(has(&shaken, "quick::CANVAS"));
            assert!(!left_out(&shaken, "QtQuick", "Canvas"));
        }

        #[test]
        fn the_parts_kept_are_in_the_order_the_whole_registration_runs_them() {
            let engine = crate::engine();
            let all: Vec<&str> = engine.registered_parts().iter().map(|p| p.name).collect();
            let shaken = kept(&[("QtQuick.Controls", "Button")], Shake::Types, &[]);
            let order: Vec<&str> = all
                .iter()
                .copied()
                .filter(|name| shaken.parts.contains(name))
                .collect();
            assert_eq!(shaken.parts, order);
            // Every part a build may write is a path under the facade.
            for name in &all {
                let (crate_name, _) = name.split_once("::").unwrap();
                assert!(
                    ["quick", "platform", "controls", "styles"].contains(&crate_name),
                    "{name}"
                );
            }
        }
    }
}
