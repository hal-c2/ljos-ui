//! `features:lint`: checks on the ledger that cucumber itself does not make.
//!
//! The step patterns are read from `steps/` so that there is one list of
//! phrasings, the one the macros register.

use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use cucumber::feature::Ext as _;
use regex::Regex;

/// Words the writing rules forbid in scenarios (they name the implementation).
const FORBIDDEN: &[&str] = &["egui", "kittest", "widget", "draw call", "crate"];
static QT_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Qt 6\.\d+").expect("static regex"));
/// What two uses of one phrasing differ in: a quoted value and a number.
/// Compiled once: `shape` asks them of every distinct step text in the ledger.
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""[^"]*""#).expect("static regex"));
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"-?\d+(\.\d+)?").expect("static regex"));
const MAX_QML_LINES: usize = 25;
/// The file a doc string is given as: `Given the file "bin/cargo":`.
static FILE_STEP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bthe file "([^"]+)":\s*$"#).expect("static regex"));
static FIRST_ARG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$\{?1\b").expect("static regex"));

#[derive(Debug, Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub files: usize,
    pub scenarios: usize,
    pub verified: usize,
    pub distinct_steps: usize,
    /// Steps without a definition, in backlog scenarios only.
    pub planned_steps: usize,
}

impl Report {
    #[must_use]
    pub fn steps_per_100_scenarios(&self) -> f64 {
        if self.scenarios == 0 {
            0.0
        } else {
            self.distinct_steps as f64 * 100.0 / self.scenarios as f64
        }
    }
}

/// Step patterns registered by the macros in `steps_source`.
///
/// # Panics
/// When a registered pattern is not a valid regex (that would also fail at run time).
#[must_use]
pub fn step_patterns(steps_source: &str) -> Vec<Regex> {
    // rustfmt puts a long pattern on a line of its own.
    let raw = Regex::new(r##"#\[(?:given|when|then)\(\s*regex = r#"(.+?)"#,?\s*\)\]"##)
        .expect("static regex");
    let bare = Regex::new(r#"#\[(?:given|when|then)\(\s*regex = r"(.+?)",?\s*\)\]"#)
        .expect("static regex");
    let plain = Regex::new(r#"#\[(?:given|when|then)\(\s*"(.+?)",?\s*\)\]"#).expect("static regex");
    let mut out: Vec<Regex> = raw
        .captures_iter(steps_source)
        .chain(bare.captures_iter(steps_source))
        .map(|c| Regex::new(&c[1]).unwrap_or_else(|e| panic!("bad step pattern {:?}: {e}", &c[1])))
        .collect();
    out.extend(
        plain
            .captures_iter(steps_source)
            .map(|c| Regex::new(&format!("^{}$", regex::escape(&c[1]))).expect("escaped")),
    );
    out
}

fn feature_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            feature_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "feature") {
            out.push(p);
        }
    }
}

fn shape(step: &str) -> String {
    NUMBER
        .replace_all(&QUOTED.replace_all(step, "\"…\""), "N")
        .into_owned()
}

/// A stand-in `cargo` a scenario gives, read a line at a time. A task of
/// `mise-tasks/` run in a linked worktree hands cargo its main checkout's
/// settings as `--config` arguments ahead of the rest, even of `--version`
/// (`cargo` in mise-tasks/_lib/env.sh). CI runs in a main checkout, where
/// none come, so a stand-in that reads its first argument before it skips
/// them passes there and fails on every developer's worktree (#1559).
#[derive(Default)]
struct StandInCargo {
    is_cargo: bool,
    skips_config: bool,
}

impl StandInCargo {
    fn new(file: Option<&str>) -> Self {
        Self {
            is_cargo: file.is_some_and(|f| f.rsplit('/').next() == Some("cargo")),
            skips_config: false,
        }
    }

    /// What is wrong with this line of the script, if anything.
    fn read(&mut self, line: &str) -> Option<String> {
        let code = line.trim_start();
        if !self.is_cargo || code.starts_with('#') {
            return None;
        }
        if code.contains("--config") {
            self.skips_config = true;
        }
        if self.skips_config || !FIRST_ARG.is_match(code) {
            return None;
        }
        // Said once per stand-in.
        self.is_cargo = false;
        Some(
            "the stand-in cargo reads its first argument before it skips the --config \
             arguments a linked worktree's task puts first; \
             start it with `while [ \"$1\" = --config ]; do shift 2; done`"
                .to_owned(),
        )
    }
}

/// The `@qt-diverges` tags of a feature file that no comment explains: the
/// line of each. The reason is a comment on the lines right above what is
/// tagged, or above the `Rule` it is in, which may give one for all of its
/// scenarios. A `Feature`'s may also be in the comment the file starts with,
/// where the sources and the Qt version alone are none. A `#` with nothing
/// after it is none anywhere.
fn unexplained_divergences(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut in_doc = false;
    let mut before_feature = true;
    let mut in_sources = false;
    let mut rule_explained = false;
    // The comments and tags right above the line that is read.
    let mut explained = false;
    let mut tagged: Option<usize> = None;
    for (i, line) in text.lines().map(str::trim).enumerate() {
        if line.starts_with("\"\"\"") {
            in_doc = !in_doc;
            continue;
        }
        if in_doc {
            continue;
        }
        // The sources are a list set in under `# Sources:`, which ends at the
        // first line that is not: what is set in elsewhere is text.
        let after_source = std::mem::take(&mut in_sources);
        if let Some(comment) = line.strip_prefix('#') {
            in_sources = before_feature && comment.starts_with(" Sources:")
                || after_source && comment.starts_with("  ");
            let version = before_feature && comment.starts_with(" Verified on");
            explained |= !(comment.is_empty() || in_sources || version);
        } else if line.starts_with('@') {
            if line.split_whitespace().any(|t| t == "@qt-diverges") {
                tagged = Some(i + 1);
            }
        } else if !(before_feature && line.is_empty()) {
            let is_rule = line.starts_with("Rule:");
            if let Some(tag) = tagged
                && !explained
                && (is_rule || !rule_explained)
            {
                out.push(tag);
            }
            if is_rule {
                rule_explained = explained;
            }
            before_feature = false;
            explained = false;
            tagged = None;
        }
    }
    out
}

/// Lint every `.feature` under `features_dir`.
#[must_use]
pub fn lint(features_dir: &Path, steps_source: &str) -> Report {
    let patterns = step_patterns(steps_source);
    let mut report = Report::default();
    let mut files = Vec::new();
    feature_files(features_dir, &mut files);
    let mut shapes = BTreeSet::new();
    // How many definitions a step's text matches. Asking every pattern is
    // slow, and most steps are written many times over, a background's once
    // for each scenario.
    let mut definitions: HashMap<String, usize> = HashMap::new();

    for path in files {
        let rel = path
            .strip_prefix(features_dir)
            .unwrap_or(&path)
            .display()
            .to_string();
        let mut err = |m: String| report.errors.push(format!("{rel}: {m}"));
        let text = fs::read_to_string(&path).unwrap_or_default();
        report.files += 1;

        let header: String = text
            .lines()
            .take_while(|l| l.starts_with('#') || l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if !header.contains("# Sources:") {
            err("missing a leading `# Sources:` block".into());
        }
        let parity = text
            .lines()
            .any(|l| l.split_whitespace().any(|w| w == "@qt-parity"));
        if parity && !QT_VERSION.is_match(&header) {
            err("a @qt-parity file must name the Qt version it was verified on (`# Verified on Qt 6.x.y`)".into());
        }

        for line in unexplained_divergences(&text) {
            err(format!(
                "line {line}: @qt-diverges without a reason; say in a comment right above it, \
                 or above its Rule, what Qt does and why Ljós differs"
            ));
        }

        let mut in_doc = false;
        let mut doc_lines = 0;
        let mut given_as: Option<&str> = None;
        let mut stand_in = StandInCargo::default();
        for (i, line) in text.lines().enumerate() {
            if !in_doc && !line.trim().is_empty() && !line.trim_start().starts_with("\"\"\"") {
                given_as = FILE_STEP
                    .captures(line)
                    .and_then(|c| c.get(1))
                    .map(|m| m.as_str());
            }
            if in_doc
                && !line.trim_start().starts_with("\"\"\"")
                && let Some(m) = stand_in.read(line)
            {
                err(format!("line {}: {m}", i + 1));
            }
            if line.trim_start().starts_with("\"\"\"") {
                if !in_doc {
                    stand_in = StandInCargo::new(given_as.take());
                }
                if in_doc && doc_lines > MAX_QML_LINES {
                    err(format!(
                        "line {}: doc string has {doc_lines} lines (max {MAX_QML_LINES})",
                        i + 1
                    ));
                }
                in_doc = !in_doc;
                doc_lines = 0;
            } else if in_doc {
                doc_lines += 1;
            }
            let lower = line.to_lowercase();
            let is_text = !line.trim_start().starts_with('#') && !in_doc;
            if is_text {
                for w in FORBIDDEN {
                    if lower.contains(w) {
                        err(format!(
                            "line {}: mentions {w:?}; scenarios speak QML, not implementation",
                            i + 1
                        ));
                    }
                }
            }
        }

        let feature = match gherkin::Feature::parse_path(&path, gherkin::GherkinEnv::default()) {
            Ok(f) => f,
            Err(e) => {
                err(format!("does not parse: {e}"));
                continue;
            }
        };
        let file_tags = feature.tags.clone();
        let feature = match feature.expand_examples() {
            Ok(f) => f,
            Err(e) => {
                err(format!("examples do not expand: {e}"));
                continue;
            }
        };
        let background: Vec<_> = feature
            .background
            .iter()
            .flat_map(|b| b.steps.iter())
            .collect();
        // A Rule's tags are its scenarios' too, as the runner and the
        // filter read them: a Rule waiting as a whole is `@backlog` once.
        let no_tags: &[String] = &[];
        let scenarios = feature.scenarios.iter().map(|s| (no_tags, s)).chain(
            feature
                .rules
                .iter()
                .flat_map(|r| r.scenarios.iter().map(|s| (r.tags.as_slice(), s))),
        );
        for (rule_tags, s) in scenarios {
            report.scenarios += 1;
            let tags: BTreeSet<&str> = file_tags
                .iter()
                .chain(rule_tags)
                .chain(&s.tags)
                .map(String::as_str)
                .collect();
            if tags
                .iter()
                .any(|t| matches!(*t, "qt-parity" | "qt-diverges" | "ljos-only" | "qt-pixels"))
            {
                report.verified += 1;
            }
            for step in background.iter().copied().chain(&s.steps) {
                let hits = definitions.get(&step.value).copied().unwrap_or_else(|| {
                    shapes.insert(shape(&step.value));
                    let hits = patterns
                        .iter()
                        .filter(|re| re.is_match(&step.value))
                        .count();
                    definitions.insert(step.value.clone(), hits);
                    hits
                });
                let backlog = tags
                    .iter()
                    .any(|t| *t == "backlog" || t.starts_with("backlog-"));
                match hits {
                    // Backlog work may use phrasings that are not built yet; they are listed as planned in the README.
                    0 if backlog => report.planned_steps += 1,
                    0 => err(format!(
                        "scenario {:?}: no step definition for {:?}",
                        s.name, step.value
                    )),
                    1 => {}
                    n => err(format!(
                        "scenario {:?}: {n} step definitions match {:?}",
                        s.name, step.value
                    )),
                }
            }
        }
    }
    report.distinct_steps = shapes.len();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: &str = r##"
        #[given("the QML:")]
        #[when(regex = r#"^"([^"]+)" is loaded$"#)]
        #[then(regex = r#"^the object "([^"]+)" (exists|does not exist)$"#)]
    "##;

    fn write(dir: &Path, name: &str, body: &str) {
        fs::write(dir.join(name), body).unwrap();
    }

    // Removed on drop, so test runs leave nothing behind in the temp dir.
    fn tmp(tag: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("ljos-lint-{tag}-"))
            .tempdir()
            .unwrap()
    }

    #[test]
    fn reads_patterns_from_macro_attributes() {
        assert_eq!(step_patterns(STEPS).len(), 3);
        assert_eq!(step_patterns(r#"#[when(regex = r"^(\d+) ms$")]"#).len(), 1);
        let wrapped = "#[given(\n    regex = r#\"^a (\\d+) long one$\"#\n)]";
        assert_eq!(step_patterns(wrapped).len(), 1);
        let wrapped = "#[then(\n    \"a long one without a regex\"\n)]";
        assert_eq!(step_patterns(wrapped).len(), 1);
    }

    #[test]
    fn a_clean_file_passes() {
        let d = tmp("clean");
        write(
            d.path(),
            "a.feature",
            "# Sources:\n#   https://doc.qt.io/\n\n@ljos-only\nFeature: F\n  Scenario: s\n    Given the QML:\n      \"\"\"qml\n      Item {}\n      \"\"\"\n    When \"A.qml\" is loaded\n    Then the object \"x\" exists\n",
        );
        let r = lint(d.path(), STEPS);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert_eq!((r.scenarios, r.verified), (1, 1));
    }

    #[test]
    fn reports_each_kind_of_problem() {
        let d = tmp("bad");
        write(
            d.path(),
            "b.feature",
            "@qt-parity\nFeature: F\n  Scenario: s\n    When the egui frame is drawn\n",
        );
        let r = lint(d.path(), STEPS).errors.join("\n");
        for needle in ["`# Sources:`", "Qt version", "no step definition", "egui"] {
            assert!(r.contains(needle), "missing {needle:?} in:\n{r}");
        }
    }

    #[test]
    fn a_step_written_again_is_reported_again() {
        let d = tmp("again");
        write(
            d.path(),
            "a.feature",
            "# Sources:\n#   x\n@ljos-only\nFeature: F\n  Background:\n    Given nothing defines this\n\n  Scenario: s\n    When \"A.qml\" is loaded\n    When \"B.qml\" is loaded\n\n  Scenario: t\n    When \"A.qml\" is loaded\n\n  @backlog\n  Scenario: u\n    When \"A.qml\" is loaded\n",
        );
        let twice = r##"
            #[when(regex = r#"^"([^"]+)" is loaded$"#)]
            #[when(regex = r#"^"A.qml" is loaded$"#)]
        "##;
        let r = lint(d.path(), twice);
        let count = |what: &str| r.errors.iter().filter(|e| e.contains(what)).count();
        assert_eq!(count("no step definition"), 2, "{:?}", r.errors);
        assert_eq!(count("2 step definitions match"), 3, "{:?}", r.errors);
        // The backlog scenario's background step is only planned.
        assert_eq!((r.planned_steps, r.distinct_steps), (1, 2));
    }

    #[test]
    fn a_backlog_rule_may_use_planned_steps() {
        let d = tmp("rule");
        write(
            d.path(),
            "r.feature",
            "# Sources:\n#   x\n@ljos-only\nFeature: F\n  Rule: built\n    Scenario: s\n      When \"A.qml\" is loaded\n\n  @backlog\n  Rule: waiting\n    Scenario: t\n      When the build is shaken\n",
        );
        let r = lint(d.path(), STEPS);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert_eq!((r.scenarios, r.planned_steps), (2, 1));
    }

    fn stand_in(script: &str) -> Vec<String> {
        let d = tmp("cargo");
        let doc: String = script.lines().map(|l| format!("      {l}\n")).collect();
        write(
            d.path(),
            "s.feature",
            &format!(
                "# Sources:\n#   x\n@ljos-only\nFeature: F\n  Background:\n    Given the file \"bin/cargo\":\n      \"\"\"sh\n{doc}      \"\"\"\n  Scenario: s\n    When \"A.qml\" is loaded\n"
            ),
        );
        lint(
            d.path(),
            &format!("{STEPS}#[given(regex = r#\"^the file \"([^\"]+)\":$\"#)]"),
        )
        .errors
    }

    #[test]
    fn a_stand_in_cargo_skips_the_settings_a_worktree_gives_before_it_reads_its_arguments() {
        let late = stand_in(
            "#!/bin/sh\n# --config is said here only in a comment\n[ \"$1\" = --version ] && exit 0\necho \"cargo $*\" | sed 's/--config [^ ]* //g'\n",
        );
        assert_eq!(late.len(), 1, "{late:?}");
        assert!(
            late[0].contains("s.feature: line 10: the stand-in cargo reads its first argument"),
            "{late:?}"
        );
        let skipping = stand_in(
            "#!/bin/sh\nwhile [ \"$1\" = --config ]; do shift 2; done\n[ \"$1\" = --version ] && exit 0\n",
        );
        assert!(skipping.is_empty(), "{skipping:?}");
        // Reading every argument at once takes the settings with them.
        let whole = stand_in("#!/bin/sh\necho \"cargo $*\" >> built.log\n");
        assert!(whole.is_empty(), "{whole:?}");
    }

    #[test]
    fn a_divergence_from_qt_needs_a_comment_that_says_why() {
        let sources = "# Sources:\n#   https://doc.qt.io/\n#\n# Verified on Qt 6.11.2.\n";
        let at = |rest: &str| unexplained_divergences(&format!("{sources}{rest}"));
        let none: [usize; 0] = [];

        // A scenario's own, on either side of its tags.
        assert_eq!(at("\nFeature: F\n\n  @qt-diverges\n  Scenario: s\n"), [8]);
        assert_eq!(
            at("\nFeature: F\n\n  # Qt does not.\n  @api-A.b @qt-diverges\n  Scenario: s\n"),
            none
        );
        assert_eq!(
            at("\nFeature: F\n\n  @qt-diverges\n  # Qt does not.\n  Scenario: s\n"),
            none
        );
        // One that stands apart, or that the scenario before has, is not it.
        assert_eq!(
            at("\nFeature: F\n  # Qt does not.\n\n  @qt-diverges\n  Scenario: s\n"),
            [9]
        );
        assert_eq!(
            at(
                "\nFeature: F\n  # Why.\n  @qt-diverges\n  Scenario: s\n    When x\n\n  @qt-diverges\n  Scenario: t\n"
            ),
            [12]
        );
        // A Rule's is for all of its scenarios, and for no other Rule's.
        assert_eq!(
            at(
                "\nFeature: F\n  # Why.\n  Rule: a\n    @qt-diverges\n    Scenario: s\n\n  Rule: b\n    @qt-diverges\n    Scenario: t\n"
            ),
            [13]
        );
        // A Feature's may be in the comment the file starts with, blank
        // lines or not, but the sources say nothing about it.
        assert_eq!(at("\n@qt-diverges\nFeature: F\n"), [6]);
        assert_eq!(at("# Qt does not.\n\n@qt-diverges\nFeature: F\n"), none);
        let header =
            |text: &str| unexplained_divergences(&format!("{text}@qt-diverges\nFeature: F\n"));
        assert_eq!(
            header("# Sources:\n#   https://a/\n#   https://b/\n# Verified on Qt 6.11.2.\n"),
            [5]
        );
        // However far the reason is set in: only what is under `Sources:` is
        // a source, up to the first line that is not.
        assert_eq!(header("#  Qt does not.\n"), none);
        assert_eq!(at("#   Qt does not.\n@qt-diverges\nFeature: F\n"), none);
        assert_eq!(
            header("# Sources:\n#   https://a/\n\n#   Qt does not.\n"),
            none
        );
        // A `#` alone says nothing, whatever it is above.
        assert_eq!(header("#\n"), [2]);
        assert_eq!(
            at("\nFeature: F\n\n  #\n  @qt-diverges\n  Scenario: s\n"),
            [9]
        );
        assert_eq!(
            at("\nFeature: F\n\n  #\n  Rule: a\n    @qt-diverges\n    Scenario: s\n"),
            [10]
        );
        // What a doc string holds is no tag.
        assert_eq!(
            at("\nFeature: F\n  Scenario: s\n    \"\"\"\n    @qt-diverges\n    \"\"\"\n"),
            none
        );

        let d = tmp("diverges");
        write(
            d.path(),
            "d.feature",
            "# Sources:\n#   x\nFeature: F\n  @qt-diverges\n  Scenario: s\n    When \"A.qml\" is loaded\n",
        );
        let r = lint(d.path(), STEPS).errors;
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(
            r[0].starts_with("d.feature: line 4: @qt-diverges without a reason"),
            "{r:?}"
        );
    }

    #[test]
    fn long_doc_strings_are_flagged() {
        let d = tmp("long");
        let body = "Item {}\n".repeat(26);
        write(
            d.path(),
            "c.feature",
            &format!(
                "# Sources:\n#   x\nFeature: F\n  Scenario: s\n    Given the QML:\n      \"\"\"qml\n{body}      \"\"\"\n"
            ),
        );
        assert!(
            lint(d.path(), STEPS)
                .errors
                .iter()
                .any(|e| e.contains("26 lines"))
        );
    }
}
