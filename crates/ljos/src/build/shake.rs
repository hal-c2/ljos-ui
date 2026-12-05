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

use ljos_compiler::reach::{self, Reach, ReachFile};
use ljos_engine::{Engine, MetaRef, Part};
use ljos_front::TypeOracle;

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

/// One piece of the closure: a type to keep, a library file to follow,
/// or a part to keep.
enum Work {
    Type(usize),
    File(String),
    Part(&'static str),
}

/// What `engine`'s parts a build of `reach` keeps when it shakes as
/// `shake`. `engine` has every part registered, in the program's order;
/// `keep` names more types (`QtQuick.Canvas`, `QtQuick.*`), as `--keep`
/// takes them; each pair of `follows` keeps its second part with its
/// first.
///
/// A type is kept with the parts that register it. Kept with it are the
/// parts that register its bases and the type it attaches, under any
/// name, and, for a type written in QML, what its file reaches: a
/// control's file names the items it is drawn with. A type written in QML
/// takes with it the files of its name its parts register under other
/// modules: which of them the program uses is the style it chooses as it
/// starts. A part kept takes the parts it needs and the files it loads.
pub fn registration<O: TypeOracle>(
    engine: &Engine,
    reach: &Reach,
    shake: Shake,
    keep: &[String],
    follows: &[(&str, &str)],
    oracle: &O,
) -> Registration {
    let parts = engine.registered_parts();
    if shake == Shake::None {
        return Registration {
            shake,
            parts: parts.iter().map(|part| part.name).collect(),
            left_out: BTreeMap::new(),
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
                    .map(|(i, _)| Work::Type(i)),
            ),
            _ => queue.extend(
                names
                    .iter()
                    .filter_map(|name| index.get(&(module.as_str(), name.as_str())))
                    .map(|&i| Work::Type(i)),
            ),
        }
    }
    for (i, ty) in types.iter().enumerate() {
        let named = format!("{}.{}", ty.module, ty.name);
        if keep.iter().any(|pattern| reach::matches(pattern, &named)) {
            queue.push_back(Work::Type(i));
        }
    }

    let mut kept: HashSet<&'static str> = HashSet::new();
    let mut wanted: HashSet<usize> = HashSet::new();
    let mut files: HashSet<String> = HashSet::new();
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
                queue.extend(part.needs.iter().map(|&need| Work::Part(need)));
                queue.extend(
                    follows
                        .iter()
                        .filter(|(first, _)| *first == part.name)
                        .filter_map(|(_, second)| by_name.get(second))
                        .map(|part| Work::Part(part.name)),
                );
                queue.extend(part.loads.iter().map(|&key| Work::File(key.to_owned())));
            }
            Work::Type(i) => {
                if !wanted.insert(i) {
                    continue;
                }
                let ty = &types[i];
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
                            .map(|(j, _)| Work::Type(j)),
                    );
                }
                if let Some(file) = &ty.file {
                    queue.push_back(Work::File(file.clone()));
                    let related = related(&ty.owners, follows);
                    queue.extend(
                        types
                            .iter()
                            .enumerate()
                            .filter(|(_, other)| {
                                other.name == ty.name
                                    && other.file.is_some()
                                    && other.owners.iter().any(|o| related.contains(o))
                            })
                            .map(|(j, _)| Work::Type(j)),
                    );
                }
            }
            Work::File(key) => {
                if !files.insert(key.clone()) {
                    continue;
                }
                let Some(compiled) = engine.library_compiled(&key) else {
                    continue;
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
                            .map(|&i| Work::Type(i)),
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
                            .map(|name| Work::File(name.clone())),
                    );
                }
            }
        }
    }

    let mut left_out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for ty in &types {
        // A type no part registered is every build's.
        if !ty.owners.is_empty() && !ty.owners.iter().any(|owner| kept.contains(owner)) {
            left_out
                .entry(ty.module.clone())
                .or_default()
                .insert(ty.name.clone());
        }
    }
    Registration {
        shake,
        parts: parts
            .iter()
            .map(|part| part.name)
            .filter(|name| kept.contains(name))
            .collect(),
        left_out,
    }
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

/// `owners` and the parts kept with any of them, either way.
fn related<'a>(owners: &[&'a str], follows: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    let mut related = owners.to_vec();
    for &(first, second) in follows {
        if owners.contains(&first) {
            related.push(second);
        }
        if owners.contains(&second) {
            related.push(first);
        }
    }
    related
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
            let _ = writeln!(
                out,
                "    engine.register_part(&::ljos::registration::{part});"
            );
        }
        for krate in crates {
            let _ = writeln!(out, "    {}(engine);", krate.path);
        }
        if self.shake != Shake::None {
            let _ = writeln!(out, "    engine.set_shaken({:?});", self.left_out_table());
        } else if self.parts.is_empty() && crates.is_empty() {
            out.push_str("    let _ = engine;\n");
        }
        out.push_str("}\n");
        out
    }
}

/// The modules `reach` names, sorted: what `ljos check --reaches` prints
/// and `mise run bundle` derives its features from.
pub fn reached_modules(reach: &Reach) -> Vec<&str> {
    reach.modules.keys().map(String::as_str).collect()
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
        registration(engine, reach, shake, &keep, &follows, &oracle)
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

        fn kept(reach: &[(&str, &str)], shake: Shake, keep: &[&str]) -> Registration {
            let engine = crate::engine();
            let reach = super::reaching(reach);
            let keep: Vec<String> = keep.iter().map(|k| (*k).to_owned()).collect();
            let oracle = EngineOracle::from_engine(&engine);
            registration(
                &engine,
                &reach,
                shake,
                &keep,
                crate::registration::FOLLOWS,
                &oracle,
            )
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
