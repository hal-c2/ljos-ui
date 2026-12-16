//! A library's registration in parts (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3): each part registers the types of
//! one area of its code, and a build that names only the parts its QML
//! reaches leaves the rest out of the binary, because nothing names their
//! types' meta functions.
//!
//! A part's dependencies are named, not linked: a part that pointed at
//! the parts it needs would keep them in every binary that has it, which
//! is right, but would also make a `static` of one crate name a `static`
//! of another's in its initialiser. The build closes over the names
//! instead, and writes the parts it keeps into the program.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::engine::Engine;
use crate::meta::MetaRef;

/// One part of a library's registration.
///
/// ```ignore
/// pub static SHAPES: Part = Part::new("quick::SHAPES", shapes::register);
/// pub static PATHS: Part = Part::new("quick::PATHS", paths::register).needs(&["quick::SHAPES"]);
/// ```
///
/// A part's name is the path of its `static` under the facade's
/// `registration` module (`quick::SHAPES` is
/// `ljos::registration::quick::SHAPES`), so a build writes a part it
/// keeps by its name.
#[derive(Clone, Copy)]
pub struct Part {
    pub name: &'static str,
    /// The parts it needs registered with it: what its types' bases, their
    /// attached types and the files of their QML are registered by when
    /// another part has them, and what its registration looks up.
    pub needs: &'static [&'static str],
    /// Kept in every build: what a program has whatever it names (the
    /// object tree, the scene's listeners, text), and what is too small
    /// to be worth leaving out.
    pub always: bool,
    /// The keys of the library files its code makes objects of by key,
    /// which no QML names (a dialog's drawn popup): a build that keeps the
    /// part follows what they reach as it follows a file of the program.
    pub loads: &'static [&'static str],
    pub register: fn(&Engine),
}

impl Part {
    pub const fn new(name: &'static str, register: fn(&Engine)) -> Part {
        Part {
            name,
            needs: &[],
            always: false,
            loads: &[],
            register,
        }
    }

    pub const fn needs(self, needs: &'static [&'static str]) -> Part {
        Part { needs, ..self }
    }

    pub const fn always(self) -> Part {
        Part {
            always: true,
            ..self
        }
    }

    pub const fn loads(self, loads: &'static [&'static str]) -> Part {
        Part { loads, ..self }
    }
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// A type as the registry has it, with the parts that registered it
/// ([`Engine::registered_types`]).
#[derive(Clone, Debug)]
pub struct RegisteredType {
    pub module: String,
    pub name: String,
    /// The parts that registered it, first first; empty for a type
    /// registered outside any part (QtQml's, an application's own), which
    /// every build has.
    pub owners: Vec<&'static str>,
    /// Its description; `None` for a type written in QML that nothing has
    /// looked up yet.
    pub meta: Option<MetaRef>,
    /// The key of the library file it is written in, for a type written
    /// in QML.
    pub file: Option<String>,
}

impl Engine {
    /// Runs `part`'s registration, unless a part of its name ran already;
    /// whether it ran. Every type registered meanwhile is the part's
    /// ([`RegisteredType::owners`]), and a part registered from within
    /// another owns its own types. The parts it [`needs`](Part::needs) are
    /// not registered by it: the build names each part it keeps.
    pub fn register_part(&self, part: &'static Part) -> bool {
        let previous = {
            let mut registry = self.inner.registry.borrow_mut();
            if registry.parts.iter().any(|p| p.name == part.name) {
                return false;
            }
            // On record before it runs, so that a registration that comes
            // back to it (a library's register calling its own parts
            // again) finds it done.
            registry.parts.push(part);
            registry.owner.replace(part.name)
        };
        // No borrow is held while it runs: it registers through the
        // engine as any registration does.
        (part.register)(self);
        self.inner.registry.borrow_mut().owner = previous;
        true
    }

    /// The parts registered, in the order they were: the order a build
    /// writes the ones it keeps in, so that a type two parts register is
    /// the one the full registration gives.
    pub fn registered_parts(&self) -> Vec<&'static Part> {
        self.inner.registry.borrow().parts.clone()
    }

    /// Every type registered, in registration order, with the parts that
    /// own it and the library file of a type written in QML.
    pub fn registered_types(&self) -> Vec<RegisteredType> {
        let mut types = self.inner.registry.borrow().registered();
        for ty in &mut types {
            if ty.file.is_none() {
                // Described already: the file is the loader's to say.
                ty.file = self.qml_type_key(&ty.module, &ty.name);
            }
        }
        types
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(engine: &Engine) {
        engine.register_module(crate::module!("Test.Parts" 1.0 => [crate::Timer]));
    }

    fn timer_again_and_c(engine: &Engine) {
        engine.register_module(crate::module!("Test.Parts" 1.0 => [crate::Timer]));
        engine.register_part(&C);
        engine.register_module(crate::module!("Test.B" 1.0 => [crate::Connections]));
    }

    fn connections(engine: &Engine) {
        engine.register_module(crate::module!("Test.C" 1.0 => [crate::Connections]));
    }

    static A: Part = Part::new("test::A", timer).always();
    static B: Part = Part::new("test::B", timer_again_and_c)
        .needs(&["test::A"])
        .loads(&["Test/B/Popup"]);
    static C: Part = Part::new("test::C", connections);

    fn owners(engine: &Engine, module: &str, name: &str) -> Vec<&'static str> {
        engine
            .registered_types()
            .into_iter()
            .find(|t| t.module == module && t.name == name)
            .unwrap_or_else(|| panic!("{module}.{name} is not registered"))
            .owners
    }

    #[test]
    fn a_part_owns_what_it_registers_and_runs_once() {
        let engine = Engine::new();
        assert!(engine.register_part(&A));
        assert!(!engine.register_part(&A));
        assert_eq!(owners(&engine, "Test.Parts", "Timer"), ["test::A"]);
        // Registered outside any part: every build has it.
        assert!(owners(&engine, "QtQml", "Timer").is_empty());
    }

    #[test]
    fn a_part_within_a_part_owns_its_own_types_and_gives_the_owner_back() {
        let engine = Engine::new();
        engine.register_part(&A);
        assert!(engine.register_part(&B));
        // Registered again by B: both own it.
        assert_eq!(
            owners(&engine, "Test.Parts", "Timer"),
            ["test::A", "test::B"]
        );
        assert_eq!(owners(&engine, "Test.C", "Connections"), ["test::C"]);
        // After C ran, what B registers is B's again.
        assert_eq!(owners(&engine, "Test.B", "Connections"), ["test::B"]);
        let names: Vec<_> = engine.registered_parts().iter().map(|p| p.name).collect();
        assert_eq!(names, ["test::A", "test::B", "test::C"]);
        // C ran within B: registering it again does nothing.
        assert!(!engine.register_part(&C));
        engine.register_module(crate::module!("Test.After" 1.0 => [crate::Timer]));
        assert!(owners(&engine, "Test.After", "Timer").is_empty());
    }

    #[test]
    fn a_part_says_what_it_needs_and_whether_every_build_has_it() {
        assert_eq!(B.needs, ["test::A"]);
        assert_eq!(B.loads, ["Test/B/Popup"]);
        assert!(A.loads.is_empty());
        assert!(A.always && !B.always);
        assert_eq!(format!("{B:?}"), "test::B");
    }
}
