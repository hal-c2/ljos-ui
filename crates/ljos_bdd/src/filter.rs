//! `BacklogFilter`: a [`Parser`] wrapper that keeps backlog scenarios out of a run.
//!
//! It has to wrap the parser, not use cucumber's `filter_run`, because `--tags`
//! *replaces* the `filter_run` closure: a naive filter would run `@backlog`
//! scenarios again as soon as someone passes `--tags`.

use std::path::Path;

use cucumber::{Parser, parser};
use futures::{StreamExt as _, stream::LocalBoxStream};
use gherkin::{Feature, Rule, Scenario};

/// The surface tags. A scenario with no surface tag is `@headless`; the runner provides
/// the ones in [`Selection::surfaces`]. `chromium` is a web engine that shows pages,
/// which a build may leave out: its scenarios also run headless, but only where one is.
const SURFACES: &[&str] = &["headless", "desktop", "android", "ios", "wgpu", "chromium"];

/// On a scenario of what a build says that has no table of Qt's types. A build that has one
/// says something else there, so the scenario is for the other build alone.
const NO_QT_TABLE: &str = "no-qt-table";

/// On a scenario of what only a build with a table of Qt's types says: one without reads QML
/// against Ljós's own types alone, and says less.
const QT_TABLE: &str = "qt-table";

/// The oracle's tag.
const QT_PARITY: &str = "qt-parity";

/// Oracle tags that keep a scenario from the Qt oracle, whatever its feature says.
const NOT_PARITY: &[&str] = &["qt-diverges", "ljos-only"];

/// On what also holds of files lowered to Ljós's API: each scenario below it
/// runs a second time with them lowered, as [`LOWERED`].
const ALSO_LOWERED: &str = "also-lowered";

/// On a scenario of an `@also-lowered` feature that is about the files as they
/// are written: it runs once.
const NOT_LOWERED: &str = "not-lowered";

/// The tag the second run of an [`ALSO_LOWERED`] scenario has, by which the
/// runner knows to lower its files.
pub const LOWERED: &str = "lowered";

/// What a run keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Surfaces this runner provides; `@backlog-<surface>` only counts for these.
    pub surfaces: Vec<String>,
    /// `--backlog`: run only the work still missing, instead of everything else.
    pub backlog_only: bool,
    /// Keep only scenarios carrying this tag (`qt-parity` when the Qt oracle is the only backend).
    pub require_tag: Option<String>,
    /// The Qt oracle is the only backend: Ljós's backlog status says nothing about whether
    /// Qt agrees, and verifying backlog expectations on Qt is the point of the oracle.
    pub oracle_only: bool,
    /// The build reads QML against a table of Qt's types (`qt_types::has_qt_table`), so a
    /// `@no-qt-table` scenario is not about it, and a `@qt-table` one is.
    pub qt_table: bool,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            surfaces: vec!["headless".into()],
            backlog_only: false,
            require_tag: None,
            oracle_only: false,
            qt_table: qt_types::has_qt_table(),
        }
    }
}

fn bare(tag: &str) -> &str {
    tag.trim_start_matches('@')
}

/// Whether the Qt oracle runs a scenario with these merged Feature + Rule +
/// Scenario tags: one of a `@qt-parity` feature that differs from Qt, or
/// that Qt cannot observe, is Ljós's alone.
#[must_use]
pub fn for_oracle(tags: &[String]) -> bool {
    let has = |t: &str| tags.iter().any(|x| bare(x) == t);
    has(QT_PARITY) && !NOT_PARITY.iter().any(|t| has(t))
}

impl Selection {
    /// `tags` are the merged Feature + Rule + Scenario tags.
    #[must_use]
    pub fn keeps(&self, tags: &[String]) -> bool {
        let has = |t: &str| tags.iter().any(|x| bare(x) == t);
        if let Some(req) = &self.require_tag
            && !has(req)
        {
            return false;
        }
        // A scenario that differs from Qt in a feature that otherwise agrees
        // inherits the feature's `@qt-parity`, and is still not the oracle's.
        if self.require_tag.as_deref() == Some(QT_PARITY) && !for_oracle(tags) {
            return false;
        }
        if self.qt_table && has(NO_QT_TABLE) || !self.qt_table && has(QT_TABLE) {
            return false;
        }
        // A scenario for another surface does not belong in this runner at all.
        let surface_tags: Vec<&str> = tags
            .iter()
            .map(|t| bare(t))
            .filter(|t| SURFACES.contains(t))
            .collect();
        if !surface_tags.is_empty()
            && !surface_tags
                .iter()
                .any(|t| self.surfaces.iter().any(|s| s == t))
        {
            return false;
        }
        let backlog = tags.iter().map(|t| bare(t)).any(|t| {
            t == "backlog"
                || t.strip_prefix("backlog-")
                    .is_some_and(|s| self.surfaces.iter().any(|own| own == s))
        });
        let parked = has("dropped") || has("blocked");
        if self.oracle_only {
            return !parked;
        }
        if self.backlog_only {
            // Dropped and blocked work cannot be picked up, so it is not "the backlog".
            backlog && !parked
        } else {
            !backlog && !parked
        }
    }

    /// `scenario`, and its second run on lowered files when its merged
    /// `tags` ask for one. The oracle has no such run: lowering is Ljós's.
    fn runs(&self, tags: &[String], scenario: Scenario) -> Vec<Scenario> {
        let has = |t: &str| tags.iter().any(|x| bare(x) == t);
        if self.oracle_only || !has(ALSO_LOWERED) || has(NOT_LOWERED) {
            return vec![scenario];
        }
        let mut lowered = scenario.clone();
        lowered.name.push_str(" (lowered)");
        lowered
            .tags
            .extend([LOWERED, "ljos-only"].map(String::from));
        vec![scenario, lowered]
    }

    fn filter(&self, mut feature: Feature) -> Feature {
        let base = feature.tags.clone();
        let merged =
            |extra: &[String]| -> Vec<String> { base.iter().chain(extra).cloned().collect() };
        let keep_scenarios =
            |this: &Self, tags: &[String], scenarios: Vec<Scenario>| -> Vec<Scenario> {
                scenarios
                    .into_iter()
                    .flat_map(|s| {
                        let tags = [tags, &s.tags].concat();
                        if this.keeps(&tags) {
                            this.runs(&tags, s)
                        } else {
                            Vec::new()
                        }
                    })
                    .collect()
            };
        feature.scenarios = keep_scenarios(self, &base, std::mem::take(&mut feature.scenarios));
        feature.rules = std::mem::take(&mut feature.rules)
            .into_iter()
            .map(|mut rule: Rule| {
                let rule_tags = merged(&rule.tags);
                rule.scenarios =
                    keep_scenarios(self, &rule_tags, std::mem::take(&mut rule.scenarios));
                rule
            })
            .collect();
        feature
    }
}

/// Command line flags the filter adds to the runner's own.
#[derive(Clone, Debug, Default, clap::Args)]
#[group(skip)]
pub struct FilterCli<C: clap::Args> {
    #[command(flatten)]
    pub inner: C,
    /// Run only `@backlog` work (not dropped or blocked) instead of the passing ledger.
    #[arg(long)]
    pub backlog: bool,
}

/// Wraps a parser and drops scenarios per [`Selection`].
#[derive(Clone, Debug)]
pub struct BacklogFilter<P> {
    inner: P,
    selection: Selection,
}

impl<P> BacklogFilter<P> {
    #[must_use]
    pub fn new(inner: P, selection: Selection) -> Self {
        Self { inner, selection }
    }
}

impl<I: AsRef<Path>, P: Parser<I>> Parser<I> for BacklogFilter<P>
where
    P::Cli: Clone + std::fmt::Debug,
{
    type Cli = FilterCli<P::Cli>;
    type Output = LocalBoxStream<'static, parser::Result<Feature>>;

    fn parse(self, input: I, cli: Self::Cli) -> Self::Output {
        let mut selection = self.selection;
        selection.backlog_only |= cli.backlog;
        self.inner
            .parse(input, cli.inner)
            .map(move |f| f.map(|f| selection.filter(f)))
            .boxed_local()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn default_run_drops_parked_and_backlog_work() {
        let sel = Selection::default();
        assert!(sel.keeps(&tags(&["qt-parity"])));
        for t in ["backlog", "backlog-headless", "dropped", "blocked"] {
            assert!(!sel.keeps(&tags(&[t])), "{t} must be dropped");
        }
    }

    #[test]
    fn other_surface_backlog_does_not_hide_a_scenario() {
        let sel = Selection::default();
        assert!(sel.keeps(&tags(&["backlog-android"])));
        assert!(
            !sel.keeps(&tags(&["android"])),
            "an android scenario is not for the headless runner"
        );
        assert!(sel.keeps(&tags(&["headless", "android"])));
    }

    #[test]
    fn backlog_run_is_the_inverse_minus_parked() {
        let sel = Selection {
            backlog_only: true,
            ..Selection::default()
        };
        assert!(sel.keeps(&tags(&["backlog"])));
        assert!(sel.keeps(&tags(&["backlog-headless"])));
        assert!(!sel.keeps(&tags(&["qt-parity"])));
        assert!(!sel.keeps(&tags(&["backlog", "blocked"])));
        assert!(!sel.keeps(&tags(&["backlog", "dropped"])));
    }

    #[test]
    fn a_scenario_qt_cannot_check_is_not_the_oracles_in_a_parity_feature() {
        assert!(for_oracle(&tags(&["qt-parity", "chromium"])));
        assert!(!for_oracle(&tags(&["qt-parity", "ljos-only"])));
        assert!(!for_oracle(&tags(&["@qt-parity", "@qt-diverges"])));
        assert!(!for_oracle(&tags(&["chromium"])));
    }

    #[test]
    fn oracle_run_verifies_backlog_expectations_too() {
        let sel = Selection {
            oracle_only: true,
            require_tag: Some("qt-parity".into()),
            ..Selection::default()
        };
        assert!(sel.keeps(&tags(&["qt-parity", "backlog"])));
        assert!(!sel.keeps(&tags(&["qt-parity", "dropped"])));
        assert!(
            !sel.keeps(&tags(&["backlog"])),
            "still needs the oracle tag"
        );
    }

    #[test]
    fn a_diverging_scenario_in_a_parity_feature_is_not_the_oracle_s() {
        let sel = Selection {
            oracle_only: true,
            require_tag: Some("qt-parity".into()),
            ..Selection::default()
        };
        assert!(!sel.keeps(&tags(&["qt-parity", "qt-diverges"])));
        assert!(!sel.keeps(&tags(&["qt-parity", "ljos-only"])));
        assert!(Selection::default().keeps(&tags(&["qt-parity", "qt-diverges"])));
    }

    #[test]
    fn a_scenario_of_a_build_without_qt_s_table_is_for_that_build() {
        let with = Selection {
            qt_table: true,
            ..Selection::default()
        };
        let without = Selection {
            qt_table: false,
            ..Selection::default()
        };
        assert!(!with.keeps(&tags(&["ljos-only", "no-qt-table"])));
        assert!(without.keeps(&tags(&["ljos-only", "no-qt-table"])));
        assert!(with.keeps(&tags(&["ljos-only"])));
        assert!(without.keeps(&tags(&["ljos-only"])));
        assert!(with.keeps(&tags(&["qt-parity", "qt-table"])));
        assert!(!without.keeps(&tags(&["qt-parity", "qt-table"])));
    }

    #[test]
    fn tags_may_be_written_with_the_at_sign() {
        assert!(!Selection::default().keeps(&tags(&["@backlog"])));
    }

    #[test]
    fn required_tag_limits_the_run() {
        let sel = Selection {
            require_tag: Some("qt-parity".into()),
            ..Selection::default()
        };
        assert!(sel.keeps(&tags(&["qt-parity"])));
        assert!(!sel.keeps(&tags(&["ljos-only"])));
        assert!(!sel.keeps(&tags(&["qt-parity", "backlog"])));
    }

    fn feature(src: &str) -> Feature {
        Feature::parse(src, gherkin::GherkinEnv::default()).unwrap()
    }

    fn names(f: &Feature) -> Vec<String> {
        f.scenarios
            .iter()
            .map(|s| s.name.clone())
            .chain(
                f.rules
                    .iter()
                    .flat_map(|r| r.scenarios.iter().map(|s| s.name.clone())),
            )
            .collect()
    }

    const SRC: &str = "\
@qt-parity
Feature: F
  Scenario: kept
    Given x
  @backlog
  Scenario: parked
    Given x
  Rule: R
    @blocked
    Scenario: blocked in rule
      Given x
    Scenario: kept in rule
      Given x
";

    #[test]
    fn filters_scenarios_and_rules() {
        let f = Selection::default().filter(feature(SRC));
        assert_eq!(names(&f), ["kept", "kept in rule"]);
    }

    #[test]
    fn what_also_holds_of_lowered_files_runs_twice() {
        let src = "\
@qt-parity @also-lowered
Feature: F
  Scenario: a
    Given x
  @not-lowered
  Scenario: as written
    Given x
  Rule: R
    Scenario: b
      Given x
";
        let f = Selection::default().filter(feature(src));
        assert_eq!(
            names(&f),
            ["a", "a (lowered)", "as written", "b", "b (lowered)"]
        );
        let second = [&f.tags[..], &f.scenarios[1].tags].concat();
        assert!(second.iter().any(|t| t == LOWERED));
        assert!(!for_oracle(&second), "Qt lowers nothing");
        let oracle = Selection {
            oracle_only: true,
            ..Selection::default()
        };
        assert_eq!(
            names(&oracle.filter(feature(src))),
            ["a", "as written", "b"]
        );
    }

    #[test]
    fn feature_level_backlog_drops_everything() {
        let f = Selection::default().filter(feature(
            "@backlog\nFeature: F\n  Scenario: a\n    Given x\n",
        ));
        assert!(names(&f).is_empty());
        let f = Selection {
            backlog_only: true,
            ..Selection::default()
        }
        .filter(feature(
            "@backlog\nFeature: F\n  Scenario: a\n    Given x\n",
        ));
        assert_eq!(names(&f), ["a"]);
    }

    #[test]
    fn example_table_tags_reach_the_expanded_scenario() {
        // cucumber's Basic parser expands outlines before we see them; the
        // expansion must carry the Examples tags or `@backlog` rows would leak.
        let src = "Feature: F\n  Scenario Outline: o\n    Given <a>\n    @backlog\n    Examples:\n      | a |\n      | 1 |\n";
        let f = gherkin::Feature::parse(src, gherkin::GherkinEnv::default()).unwrap();
        let expanded = cucumber::feature::Ext::expand_examples(f).unwrap();
        assert_eq!(expanded.scenarios.len(), 1);
        assert!(Selection::default().filter(expanded).scenarios.is_empty());
    }
}
