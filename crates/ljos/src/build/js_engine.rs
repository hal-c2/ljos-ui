//! Whether a shaken build's program needs the JS engine (QuickJS)
//! (features/tooling/no-js-engine.feature): a program built without it
//! refuses, when the file loads, a file with a binding, handler or function
//! the compiler lowered to neither tier 0 nor tier 1, or one that imports
//! a script. So a build can leave the engine out only when no file it
//! carries has one: the QML its root reaches, as its pack carries it, and
//! the toolkit's own files it carries (a control's style file is QML too).
//! A packed program registers no AOT code, so only the two tiers count.

use std::fmt;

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

impl JsEngine {
    /// Of `files`, each with the name a place is given under, the places
    /// that need the JS engine.
    pub(crate) fn of<'a>(files: impl IntoIterator<Item = (String, &'a CompiledFile)>) -> Self {
        let mut places = Vec::new();
        for (name, file) in files {
            places.extend(places_of(&name, file));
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
/// engine reads them when the file loads.
fn places_of(name: &str, file: &CompiledFile) -> Vec<String> {
    let mut places = Vec::new();
    // A script is run by the JS engine whatever its file's tiers are.
    let mut named_once = std::collections::HashSet::new();
    for script in file
        .scripts
        .iter()
        .filter(|s| named_once.insert(s.key.as_str()))
    {
        let named = if script.path.is_empty() {
            &script.key
        } else {
            &script.path
        };
        places.push(format!("{name}: script \"{named}\""));
    }
    let lowered = ljos_engine::lowered(file);
    for (expr, lowered) in file.exprs.iter().zip(lowered) {
        if lowered {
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
    pub fn js_engine<O: ljos_front::TypeOracle>(
        &self,
        source: &ljos_engine::MapSource,
        engine: &ljos_engine::Engine,
        reach: &super::Reach,
        oracle: &O,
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
            reach.files.contains(&name).then_some((name, file))
        });
        let closure = self.closure(engine, reach, oracle);
        let library = closure.files.iter().filter_map(|key| {
            let file = engine.library_compiled(key)?;
            Some((file.dialect.file_name(key), file))
        });
        let files: Vec<_> = own.chain(library).collect();
        JsEngine::of(files.iter().map(|(name, file)| (name.clone(), &**file)))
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
