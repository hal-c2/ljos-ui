//! The real [`FrontEnd`]: `qml_check`, `qml_lint` and `type_lookup` over
//! `ljos_syntax`, `ljos_front` and the `qt_types` registry.
//!
//! # Principle
//!
//! Agents trust a clean result, so everything here reports only what the
//! front end can decide with confidence. Where it cannot (an import it does
//! not know, a type whose members the Qt table does not carry, a script
//! inside a `Connections`), it stays silent about that object rather than
//! guess. A missed problem is cheaper than a false alarm an agent "fixes".
//!
//! # Diagnostic codes
//!
//! Emitted by `qml_check` and `qml_lint` alike. The ones `ljos_front` raises
//! carry its own `Code` (`Code::as_str`), so the strings below are the
//! front end's, not a reading of its messages. Lines and columns are 1-based
//! (columns count characters).
//!
//! | Code | Severity | Meaning |
//! |---|---|---|
//! | `io` | error | The file could not be read as UTF-8 text. |
//! | `syntax` | error | The parser rejected the file. The file is then not analysed further. |
//! | `unknown-module` | warning | An `import` names a module that neither Qt's table nor the project's `qmldir`/CMake files know. Type errors in that file are held back, because the module may provide the type. |
//! | `unknown-type` | error | An object type, or the type an attached property is written on (`Layout.fillWidth`), is not provided by anything the file imports. |
//! | `unknown-property` | error, warning | A binding names a property the object's type definitely does not have. Held back where the type chain is not fully known, including a component whose file did not parse whole, a type only the program's own table describes, and one of a module Ljós does not have, which stands in as an empty `Item`. A warning where only Ljós's own table describes the object, as the compiler's is: that table may lack what Qt has. It has every member of a value (`font`), so those are errors. |
//! | `unknown-signal` | error, warning | A handler (`onFoo`) for a signal the object's type definitely does not have (same holds and same severity as above). |
//! | `duplicate-id` | error | Two objects of one component share an `id`. |
//! | `duplicate-name` | error | One object declares two properties, two signals or two functions of one name, or a signal or function named as one of its properties' change signals (`pChanged`). A property and a method may share a name. |
//! | `unknown-alias-target` | error | A `property alias` points at an id the component does not have. |
//! | `unresolved-name` | warning | A free name in a binding that QML's lookup order cannot find, and that nothing else in the project provides. Warning, not error: a delegate's model role or a name the creating component supplies cannot be seen from one file. |
//! | `semantic` | error | Any other error the front end's analysis raises that has no code of its own yet; the message says what. |
//! | `invalid-assignment` | error | A value written for a property that cannot hold it, in qml6's words: a string for a number (`number expected`), a name that is no colour, a key of no enumeration (`unknown enumeration`), a number for a list. |
//! | `unknown-member` | error, warning | `Type.member` in a script naming a key or singleton member the type does not have (an error), or `id.member` naming a member the object the id names does not have (a warning: Qt reads it as `undefined`). |
//! | `script-syntax` | error | A script in the file does not parse as JavaScript. |
//! | `script-unavailable` | error | A script or a shader the file imports cannot be used. |
//! | `not-creatable` | error | An object of a type nothing may make (a `pragma Singleton` file's). |
//!
//! The last five are the compiler's (as `ljos check` reports them); the
//! compiler may also say what the front end does, with the front end's
//! codes. Where both say something at one place the front end's finding is
//! reported, an error if the compiler's was. What the compiler says is held
//! back where the front end holds back, and in a file that a type reaches of
//! which only the name is known ([`LjosFrontEnd::with_types`]).
//!
//! # Lint rules (`qml_lint` only)
//!
//! | Code | Severity | Rule |
//! |---|---|---|
//! | `a11y-unnamed-interactive` | warning | A `MouseArea` or `TapHandler` that handles clicks or taps, with no `Accessible.name` or `Accessible.ignored` on it or its parent object. |
//! | `a11y-unnamed-icon-button` | warning | A Controls button (`Button`, `ToolButton`, ...) given an icon and no `text`, `action`, `contentItem` or `Accessible.name`. |
//! | `a11y-unnamed-image` | warning | An `Image` with neither `Accessible.name` nor `Accessible.ignored`, not inside a named parent or a button. |
//! | `i18n-untranslated-string` | hint | A literal string bound to `text`, `title`, `placeholderText`, `ToolTip.text` or `Accessible.name`/`description` and not written as `` t`…` `` (`qsTr` in Qt QML). Literals without a letter are ignored. |
//! | `i18n-qstr-non-literal` | warning | `qsTr(...)` whose first argument is not a literal, which the translation tools cannot extract. |
//! | `decl-mirror-handler` | hint | `onFooChanged: bar = foo`, where nothing else writes `bar`: the binding `bar: foo`. |
//! | `decl-mode-by-handlers` | hint | Handlers that each set the same two or more item properties to values written out: states. |
//! | `decl-imperative-animation` | hint | An animation started from another's `onFinished`, or opposite animations of one property started from script: a `SequentialAnimation`, a `Transition` or a `Behavior`. |
//! | `decl-visibility-juggling` | hint | One item's `visible` or `opacity` set to values written out from several handlers: a binding or states. |
//!
//! The design rules are in `design/` and the declarative ones in
//! `declarative.rs` (`docs/declarative.md`).
//!
//! # Known limits
//!
//! Types that Qt writes as QML files (the Controls styles) have no members of
//! their own in the table, only the ones they inherit; an extra property a
//! style adds would be reported as unknown. Names that only a model provides
//! to a delegate (`display`, roles) are seen as unresolved when the delegate
//! is its own file. Both are why those cases are warnings or held back.

mod allow;
mod check;
mod compiled;
mod declarative;
mod design;
mod facts;
mod lint;
mod load;
mod lookup;
mod named;
mod usage;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use ljos_mcp_core::SurfaceError;

pub use usage::{ApiUse, Resolution, Usage};

use crate::{Diagnostic, FrontEnd, ModuleInfo, Severity, TypeInfo};

/// The analysis behind the authoring tools. It holds only the project root,
/// so a call always sees the files as they are on disk now (an agent edits
/// between calls); nothing is cached.
#[derive(Clone, Debug)]
pub struct LjosFrontEnd {
    root: PathBuf,
    /// The module and name of each type the program registers itself.
    types: Vec<(String, String)>,
    import_path: Vec<PathBuf>,
}

impl LjosFrontEnd {
    /// `root` is the canonical project directory; module discovery
    /// (`qmldir`, `CMakeLists.txt`) and type keys are relative to it.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            types: Vec::new(),
            import_path: Vec::new(),
        }
    }

    /// With the types the program registers itself, by module and name
    /// (its `ljostypes.json`): a name of such a module is that type, not
    /// one of Qt's of the same name. What the type has is not read, so
    /// nothing is said of a member written on one, nor by the compiler of a
    /// file that uses one, itself or through a component that is one.
    #[must_use]
    pub fn with_types(mut self, types: impl IntoIterator<Item = (String, String)>) -> Self {
        self.types.extend(types);
        self
    }

    /// With the modules below each of `roots`, which the program imports
    /// from outside the project (`ljos check -I`). To a check their types
    /// are known by name, as those of [`with_types`](Self::with_types) are,
    /// but to the compiler, which reads their files with the project's.
    /// [`api_uses`](Self::api_uses) reads those files too, for what the
    /// types are built on.
    #[must_use]
    pub fn with_import_path(mut self, roots: impl IntoIterator<Item = PathBuf>) -> Self {
        self.import_path.extend(roots);
        self
    }

    /// Every type and member of a module that the `.qml` files below the
    /// root use (`ljos check --port`). Whether Ljós has them is for
    /// [`api::status`](crate::api::status) to say.
    pub fn api_uses(&self) -> Usage {
        usage::collect(self)
    }

    /// What the front end alone finds in `files`, with the lints when
    /// `lint` says so: what `qml_check` and `qml_lint` report less the
    /// compiler's. For a tool that compiles the files itself (`ljos check`).
    pub fn front_findings(&self, files: &[PathBuf], lint: bool) -> Vec<Diagnostic> {
        check::run(self, files, lint).0
    }

    fn analyse(&self, files: &[PathBuf], lint: bool) -> Vec<Diagnostic> {
        let (qml, modules): (Vec<PathBuf>, Vec<PathBuf>) =
            files.iter().cloned().partition(|path| {
                path.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(ljos_ir::files::is_component_extension)
            });
        let (found, held) = check::run(self, &qml, lint);
        let mut out = compiled::merge(self, &qml, found, &held);
        out.extend(compiled::modules(self, &modules));
        out
    }
}

impl FrontEnd for LjosFrontEnd {
    fn check(&self, files: &[PathBuf]) -> Result<Vec<Diagnostic>, SurfaceError> {
        Ok(self.analyse(files, false))
    }

    fn lint(&self, files: &[PathBuf]) -> Result<Vec<Diagnostic>, SurfaceError> {
        Ok(self.analyse(files, true))
    }

    fn type_lookup(&self, module: &str, name: &str) -> Result<TypeInfo, SurfaceError> {
        lookup::type_info(module, name).or_else(|absent| {
            lookup::project_type_info(&self.root, module, name).unwrap_or(Err(absent))
        })
    }

    fn module_types(&self, module: &str) -> Result<ModuleInfo, SurfaceError> {
        lookup::module_info(module)
            .or_else(|absent| lookup::project_module_info(&self.root, module).ok_or(absent))
    }
}

pub(crate) fn diagnostic(
    path: &Path,
    source: &str,
    offset: u32,
    severity: Severity,
    code: &str,
    message: impl Into<String>,
) -> Diagnostic {
    let (line, column) = ljos_syntax::position(source, offset);
    // A rule with a guideline says what to write instead; the others say it
    // in their message.
    let guided = crate::lint(code).and_then(|l| Some((l.fix, l.guide()?)));
    Diagnostic {
        file: path.to_string_lossy().into_owned(),
        line: line as u32,
        column: column as u32,
        severity,
        code: code.to_owned(),
        message: message.into(),
        fix: guided.as_ref().map(|(fix, _)| (*fix).to_owned()),
        guide: guided.map(|(_, guide)| guide),
    }
}

/// The last part of a dotted name: `Text` of `QtQuick.Text`, `color` of
/// `border.color`.
pub(crate) fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The candidate closest to `name`, if one is close enough to be a typo:
/// within a third of the name's length (at least one edit).
pub(crate) fn closest<'c>(
    name: &str,
    candidates: impl IntoIterator<Item = &'c str>,
) -> Option<&'c str> {
    let limit = (name.chars().count() / 3).max(1);
    candidates
        .into_iter()
        .filter(|c| *c != name)
        .map(|c| (edit_distance(name, c), c))
        .filter(|(d, _)| *d <= limit)
        // Ties go to the alphabetically first so the answer is stable.
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)))
        .map(|(_, c)| c)
}

/// Up to `limit` names closest to `name`, nearest first.
pub(crate) fn nearest<'c>(
    name: &str,
    candidates: impl IntoIterator<Item = &'c str>,
    limit: usize,
) -> Vec<&'c str> {
    let name_lower = name.to_lowercase();
    let mut scored: BTreeSet<(usize, &str)> = BTreeSet::new();
    for c in candidates {
        let c_lower = c.to_lowercase();
        let mut d = edit_distance(&name_lower, &c_lower);
        // A shared prefix or substring is a better hint than a small edit
        // distance on short names.
        if c_lower.contains(&name_lower) || name_lower.contains(&c_lower) {
            d = d.min(1);
        }
        if d <= (name.chars().count() / 2).max(2) {
            scored.insert((d, c));
        }
    }
    scored.into_iter().take(limit).map(|(_, c)| c).collect()
}

/// Optimal string alignment distance: an insertion, deletion, substitution or
/// swap of neighbours each cost one, because swapped letters (`widht`) are the
/// typo people make most.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_finds_typos_and_ignores_far_names() {
        assert_eq!(closest("colr", ["color", "radius", "width"]), Some("color"));
        assert_eq!(closest("widht", ["width", "height"]), Some("width"));
        assert_eq!(closest("zzzz", ["color", "radius"]), None);
        // An exact match is not a suggestion.
        assert_eq!(closest("color", ["color"]), None);
    }

    #[test]
    fn nearest_orders_by_distance_and_caps() {
        let got = nearest(
            "Rectangl",
            ["Rectangle", "Text", "RectangleItem", "Image"],
            2,
        );
        assert_eq!(got, ["Rectangle", "RectangleItem"]);
    }
}
