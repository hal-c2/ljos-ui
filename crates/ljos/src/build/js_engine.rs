//! Whether a shaken build's program needs the JS engine (QuickJS)
//! (features/tooling/no-js-engine.feature): a program built without it
//! refuses, when the file loads, a file with a binding, handler or function
//! that nothing but the engine runs. Tier 0 and tier 1 run what they can;
//! for the rest, the scripts a file imports among it, the build of such a
//! program writes Rust ([`rust_for`]), which its `modules.rs` registers. So
//! a build can leave the engine out only when every file it carries is
//! covered: the QML its root reaches, as its pack carries it, and the
//! toolkit's own files it carries (a control's style file is QML too).
//!
//! An update brings a pack and no Rust, so the two tiers alone cover its
//! own files ([`Runs::Tiers`]). The toolkit's files it uses are those the
//! program kept, with the Rust the program registers for them.

use std::fmt;

use ljos_aot::{Generated, Outcome};
use ljos_engine::ComponentSource as _;
use ljos_ir::{BindingKind, CompiledFile};

/// What a build's program needs of the JS engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsEngine {
    /// Every file it carries runs without one.
    Without,
    /// These places need one, each `Main.qml:4:11: binding` or `Main.qml:
    /// script "logic.js"`, in the order the files are read.
    Needs(Vec<String>),
    /// It cannot tell, and keeps the engine: why.
    Keeps(&'static str),
}

/// What runs the expressions of an application's own files when the JS
/// engine does not. The toolkit's files have the Rust their program was
/// built with either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Runs {
    /// Tier 0 and tier 1, and the Rust the program's build writes for the
    /// rest.
    TiersAndRust,
    /// Tier 0 and tier 1 alone: the files come in an update, which
    /// carries no Rust.
    Tiers,
}

/// The Rust a program without the JS engine registers for `file`: that of
/// the scripts it imports, and of the expressions neither tier 0 nor tier 1
/// runs. Those the tiers run have none, as it would only add to the
/// program's size. `None` for a file that needs none.
pub(crate) fn rust_for(file: &CompiledFile, oracle: &super::AnyOracle) -> Option<Generated> {
    let lowered = ljos_engine::lowered(file);
    if file.scripts.is_empty() && !lowered.contains(&false) {
        return None;
    }
    let generated = ljos_compiler::aot::generate_alone(file, oracle, super::RUNTIME, &lowered);
    (generated.compiled() > 0 || !generated.scripts.is_empty()).then_some(generated)
}

/// The table of the Rust a program without the JS engine registers
/// (`ljos_aot::assemble`): of the files of `own`, its pack read back, that
/// `reach` reaches, which are those [`JsEngine`] counts, and of the toolkit's
/// files `library` of `engine`. Each is read as the program loads it, for
/// code is matched to a file by its content. `None` when none needs any.
pub(crate) fn rust_of(
    own: Option<&ljos_engine::MapSource>,
    reach: &super::Reach,
    engine: &ljos_engine::Engine,
    library: &std::collections::BTreeSet<String>,
    oracle: &super::AnyOracle,
) -> Option<String> {
    let own = own.into_iter().flat_map(|pack| {
        pack.keys().filter_map(move |key| {
            let file = pack.load(key)?;
            let reached = reach.files.contains(&file.dialect.file_name(key));
            Some((key, reached.then(|| rust_for(&file, oracle))??))
        })
    });
    let library = library.iter().filter_map(|key| {
        let file = engine.library_compiled(key)?;
        Some((key.as_str(), rust_for(&file, oracle)?))
    });
    let generated: Vec<_> = own.chain(library).collect();
    if generated.is_empty() {
        return None;
    }
    let named: Vec<_> = generated.iter().map(|(key, rust)| (*key, rust)).collect();
    Some(ljos_aot::assemble(super::RUNTIME, &named))
}

impl JsEngine {
    /// Of `files`, each with the name a place is given under and the Rust
    /// its program registers for it, the places that need the JS engine.
    pub(crate) fn of<'a>(
        files: impl IntoIterator<Item = (String, &'a CompiledFile, Option<Generated>)>,
    ) -> Self {
        let mut places = Vec::new();
        for (name, file, rust) in files {
            places.extend(places_of(&name, file, rust.as_ref()));
        }
        if places.is_empty() {
            JsEngine::Without
        } else {
            JsEngine::Needs(places)
        }
    }

    /// The line a build's report says it in: `runs without the JS engine`,
    /// `needs the JS engine: Main.qml:4:11: binding (and 2 more places)`,
    /// or `needs the JS engine: …` with why it cannot tell.
    pub fn line(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for JsEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsEngine::Without => f.write_str("runs without the JS engine"),
            JsEngine::Keeps(why) => write!(f, "needs the JS engine: {why}"),
            JsEngine::Needs(places) => {
                // The first is the one the program would refuse first; the
                // rest are counted, as `ljos check --stats` lists them.
                let Some(first) = places.first() else {
                    return f.write_str("needs the JS engine");
                };
                write!(f, "needs the JS engine: {first}")?;
                match places.len() - 1 {
                    0 => Ok(()),
                    1 => f.write_str(" (and 1 more place)"),
                    more => write!(f, " (and {more} more places)"),
                }
            }
        }
    }
}

/// The places of `file` a program without the JS engine refuses, as the
/// engine reads them when the file loads. `rust` is what the program
/// registers for it.
fn places_of(name: &str, file: &CompiledFile, rust: Option<&Generated>) -> Vec<String> {
    let mut places = Vec::new();
    // A script runs without the JS engine only when all of it is Rust.
    let whole = |key: &str| rust.is_some_and(|rust| rust.scripts.iter().any(|s| s == key));
    let mut named_once = std::collections::HashSet::new();
    for script in file
        .scripts
        .iter()
        .filter(|s| !whole(&s.key) && named_once.insert(s.key.as_str()))
    {
        let named = if script.path.is_empty() {
            &script.key
        } else {
            &script.path
        };
        places.push(format!("{name}: script \"{named}\""));
    }
    let lowered = ljos_engine::lowered(file);
    // Tier 1 runs these, but not to the end JavaScript has.
    let writes = ljos_compiler::aot::value_writes(file);
    let in_rust = |at: usize| {
        rust.is_some_and(|rust| matches!(rust.outcomes.get(at), Some(Outcome::Compiled)))
    };
    for (at, (expr, lowered)) in file.exprs.iter().zip(lowered).enumerate() {
        if (lowered && writes[at].is_none()) || in_rust(at) {
            continue;
        }
        let kind = match expr.kind {
            BindingKind::Property => "binding",
            BindingKind::Handler => "signal handler",
            BindingKind::Function => "function",
        };
        places.push(format!(
            "{name}:{}:{}: {kind}",
            expr.span.line, expr.span.column
        ));
    }
    places
}

impl super::Options {
    /// Whether the program a build of `reach` makes needs the JS engine:
    /// of `source`'s files those `reach` reaches, as the pack carries them
    /// (each component and export nothing uses left out), and the library
    /// files of `engine` the build carries. `engine` has every module the
    /// QML was compiled against, and `source` is compiled against it, as
    /// the program's build compiles. A build that does not shake may load
    /// any file of the toolkit, and keeps the engine.
    ///
    /// What the program's build writes Rust for
    /// ([`without_js`](Self::without_js)) needs no engine. A program that
    /// takes signed updates ([`with_update_key`](Self::with_update_key))
    /// has its own files held to tier 0 and tier 1 all the same: an update
    /// brings no Rust, so one like the program itself would need the engine.
    pub fn js_engine(
        &self,
        source: &ljos_engine::MapSource,
        engine: &ljos_engine::Engine,
        reach: &super::Reach,
        oracle: impl Into<super::AnyOracle>,
    ) -> JsEngine {
        let runs = if self.update_key.is_some() {
            Runs::Tiers
        } else {
            Runs::TiersAndRust
        };
        self.js_engine_beside(source, engine, reach, &oracle.into(), runs)
    }

    /// [`js_engine`](Self::js_engine), for own files whose expressions
    /// `runs` runs.
    pub(crate) fn js_engine_beside(
        &self,
        source: &ljos_engine::MapSource,
        engine: &ljos_engine::Engine,
        reach: &super::Reach,
        oracle: &super::AnyOracle,
        runs: Runs,
    ) -> JsEngine {
        if self.shake() == super::Shake::None {
            return JsEngine::Keeps(
                "a build that does not shake carries every file, and one of them may need it",
            );
        }
        // A WorkerScript's or Worker's script runs on the JS engine, on a
        // thread of its own.
        if reach.needs.contains(&super::Need::Worker) {
            return JsEngine::Keeps("a WorkerScript or Worker runs its script on it");
        }
        let mut carried = source.clone();
        if reach.root.is_some() {
            self.shake_code(&mut carried, reach);
        }
        let keys: Vec<String> = carried.keys().map(str::to_owned).collect();
        let own = keys.iter().filter_map(|key| {
            let file = carried.load(key)?;
            let name = file.dialect.file_name(key);
            reach.files.contains(&name).then_some((name, file, runs))
        });
        let closure = self.closure(engine, reach, oracle);
        let library = closure.files.iter().filter_map(|key| {
            let file = engine.library_compiled(key)?;
            Some((file.dialect.file_name(key), file, Runs::TiersAndRust))
        });
        let files: Vec<_> = own.chain(library).collect();
        JsEngine::of(files.iter().map(|(name, file, runs)| {
            let rust = match runs {
                Runs::TiersAndRust => rust_for(file, oracle),
                Runs::Tiers => None,
            };
            (name.clone(), &**file, rust)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_first_place_and_counts_the_rest() {
        assert_eq!(JsEngine::Without.line(), "runs without the JS engine");
        let one = JsEngine::Needs(vec!["Main.qml:4:11: binding".into()]);
        assert_eq!(one.line(), "needs the JS engine: Main.qml:4:11: binding");
        let three = JsEngine::Needs(vec![
            "Main.qml:4:11: binding".into(),
            "Main.qml: script \"logic.js\"".into(),
            "Page.qml:2:3: signal handler".into(),
        ]);
        assert_eq!(
            three.line(),
            "needs the JS engine: Main.qml:4:11: binding (and 2 more places)"
        );
        assert_eq!(JsEngine::Keeps("why").line(), "needs the JS engine: why");
    }
}
