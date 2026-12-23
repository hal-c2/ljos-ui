//! What the audit found, and the report of it.

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;

use ljos_design::{Rule, Severity};
use ljos_engine::ObjectId;
use serde_json::{Value, json};

use crate::matrix::MatrixPoint;

/// Where an item is on the window, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Bounds {
    fn json(self) -> Value {
        let n = |v: f64| (v * 10.0).round() / 10.0;
        json!({"x": n(self.x), "y": n(self.y), "width": n(self.width), "height": n(self.height)})
    }
}

/// One thing the audit found.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// The rule's code, as `ljos_design` has it: `layout-offscreen`.
    pub code: &'static str,
    pub rule: &'static Rule,
    /// The item, when it is still there to ask.
    pub item: Option<ObjectId>,
    /// `file:line:column` of the QML that made the item; `None` for an
    /// item made in Rust.
    pub place: Option<String>,
    /// Where the component that declares the item is used, the nearest
    /// first, when `place` is inside one: the line of the application's
    /// page that says `Entry {}`, then the line that says `Page {}`. Tells
    /// apart the uses of one component, which share `place`.
    pub used_at: Vec<String>,
    /// The item's accessible role (`button`) and name, when it has a node.
    pub role: Option<String>,
    pub name: Option<String>,
    /// A locator `app_find` takes to find the item again.
    pub locator: Option<String>,
    pub bounds: Option<Bounds>,
    /// What was measured against what the rule allows:
    /// `2.9:1 < 4.5:1`, `text needs 212 px, has 160`.
    pub measured: Option<String>,
    /// What is wrong and what to do, starting with what the item is.
    pub message: String,
    /// Where in the matrix it shows; empty for an audit of the scene as
    /// it is.
    pub points: Vec<MatrixPoint>,
}

impl Finding {
    pub fn severity(&self) -> Severity {
        self.rule.severity
    }

    /// Whether the finding is at `at`: at the item's own place, or where a
    /// component it is part of is used. `at` is a file (`Settings.qml`,
    /// `pages/Settings.qml`), with a line or a line and column when it
    /// means one use (`Settings.qml:14`).
    pub fn is_at(&self, at: &str) -> bool {
        self.places_at(at).next().is_some()
    }

    /// Those of the finding's places that `at` names.
    fn places_at<'a>(&'a self, at: &'a str) -> impl Iterator<Item = &'a str> {
        self.place
            .iter()
            .chain(&self.used_at)
            .map(String::as_str)
            .filter(move |p| names_place(at, p))
    }

    /// The finding for a tool or a UI to list and highlight.
    pub fn json(&self) -> Value {
        let mut v = json!({
            "code": self.code,
            "severity": self.rule.severity,
            "area": self.rule.area,
            "message": self.message,
            "fix": self.rule.fix,
            "guide": self.rule.guide(),
        });
        let o = v.as_object_mut().expect("an object");
        let mut put = |k: &str, x: Option<Value>| {
            if let Some(x) = x {
                o.insert(k.into(), x);
            }
        };
        put("role", self.role.clone().map(Value::from));
        put("name", self.name.clone().map(Value::from));
        put("locator", self.locator.clone().map(Value::from));
        put("source", self.place.clone().map(Value::from));
        put(
            "usedAt",
            (!self.used_at.is_empty()).then(|| json!(self.used_at)),
        );
        put("bounds", self.bounds.map(Bounds::json));
        put("measured", self.measured.clone().map(Value::from));
        if !self.points.is_empty() {
            o.insert(
                "points".into(),
                self.points.iter().map(|p| p.to_string()).collect(),
            );
        }
        v
    }
}

/// A place and where the component it is in is used, each without `strip`
/// (the project's directory) at its front:
/// `Entry.qml:4:5, used at Settings.qml:14:9, Main.qml:8:5`.
pub(crate) fn place_words(place: &str, used_at: &[String], strip: &str) -> String {
    let short = |p: &str| {
        if strip.is_empty() {
            return p.to_string();
        }
        p.strip_prefix(strip)
            .unwrap_or(p)
            .trim_start_matches('/')
            .to_string()
    };
    let mut out = short(place);
    for (i, used) in used_at.iter().enumerate() {
        out.push_str(if i == 0 { ", used at " } else { ", " });
        out.push_str(&short(used));
    }
    out
}

/// A place's file, and the line and column after it, those it has.
fn file_and_numbers(place: &str) -> (&str, Vec<&str>) {
    let mut file = place;
    let mut numbers = Vec::new();
    while let Some((rest, n)) = file.rsplit_once(':')
        && numbers.len() < 2
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        numbers.insert(0, n);
        file = rest;
    }
    (file, numbers)
}

/// Whether `at` (`Settings.qml`, `pages/Settings.qml:14`) names `place`
/// (`file:///app/pages/Settings.qml:14:9`): whole names of the path from
/// its end, then as much of the line and column as `at` says.
pub fn names_place(at: &str, place: &str) -> bool {
    let (at, said) = file_and_numbers(at);
    let (file, numbers) = file_and_numbers(place);
    !at.is_empty()
        && file
            .strip_suffix(at)
            .is_some_and(|before| before.is_empty() || at.starts_with('/') || before.ends_with('/'))
        && numbers.starts_with(&said)
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(place) = &self.place {
            write!(f, "{}: ", place_words(place, &self.used_at, ""))?;
        }
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// What an audit found, each rule's findings in the order the rules run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The points of the matrix the scene was audited at.
    pub points: Vec<MatrixPoint>,
    /// How many findings `max_findings` left out.
    pub left_out: usize,
    /// How many of each severity `max_findings` left out (error, warning,
    /// hint): [`Report::count`] counts what was found, not what is listed,
    /// so a gate on errors holds whatever the limit.
    pub left_out_by: [usize; 3],
    /// The modules standing in as empty Items (`QtGraphs`): what they
    /// show is not audited, and nothing is held against what lies on it.
    pub unseen: Vec<String>,
    /// The scene's clock when the audit was done: `now`, or later when
    /// the acting checks let animations run. The scene was last framed at
    /// this time; a host that frames it with a clock of its own moves that
    /// clock here first, so that time does not run backwards for it.
    pub until: ljos_runtime::Time,
    /// The codes asked for that were not checked, sorted: no finding of
    /// one says nothing about it. Most are left out because the audit was
    /// not let act ([`crate::Options::act`]); [`Report::why_not_checked`]
    /// says why each was.
    pub not_checked: Vec<&'static str>,
    /// Each code of [`Report::not_checked`] with why it was not checked,
    /// in a sentence.
    pub why_not_checked: Vec<(&'static str, &'static str)>,
    /// The allow entries of [`Report::without`] whose place is in more
    /// than one file, each in a sentence that names the files. They
    /// allowed nothing.
    pub ambiguous: Vec<String>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    /// The findings of one rule.
    pub fn of<'a>(&'a self, code: &'a str) -> impl Iterator<Item = &'a Finding> + 'a {
        self.findings.iter().filter(move |f| f.code == code)
    }

    /// The codes found, each once, sorted.
    pub fn codes(&self) -> Vec<&'static str> {
        let mut codes: Vec<&'static str> = self.findings.iter().map(|f| f.code).collect();
        codes.sort_unstable();
        codes.dedup();
        codes
    }

    /// The report without the findings a test allows. An entry is a
    /// rule's code, for every finding of it, or a code and a place
    /// ([`Finding::is_at`]) for those there:
    /// `a11y-target-size at Settings.qml:14` is what the component that
    /// line of the application makes has, and no other use of it.
    ///
    /// A place that is in the files of two directories
    /// (`pages/Settings.qml`, `admin/Settings.qml`) does not say which is
    /// meant: its entry allows nothing, and the report says so
    /// ([`Report::ambiguous`]).
    pub fn without(mut self, allowed: &[&str]) -> Report {
        let mut entries = Vec::new();
        for entry in allowed {
            let Some((code, at)) = entry.split_once(" at ") else {
                entries.push((*entry, None));
                continue;
            };
            let files: BTreeSet<&str> = self
                .of(code)
                .flat_map(|f| f.places_at(at))
                .map(|p| file_and_numbers(p).0)
                .collect();
            if files.len() > 1 {
                let files = files.into_iter().collect::<Vec<_>>().join(" and ");
                self.ambiguous.push(format!(
                    "\"{entry}\" allows nothing: it can mean {files}; write more of the path"
                ));
            } else {
                entries.push((code, Some(at)));
            }
        }
        self.findings.retain(|f| {
            !entries
                .iter()
                .any(|(code, at)| *code == f.code && at.is_none_or(|at| f.is_at(at)))
        });
        self
    }

    /// How many findings have this severity, those `max_findings` left
    /// out too.
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity() == severity)
            .count()
            + self.left_out_by[severity_index(severity)]
    }

    /// The report for a tool: the findings, how many of each severity,
    /// and the points audited.
    pub fn json(&self) -> Value {
        json!({
            "findings": self.findings.iter().map(Finding::json).collect::<Vec<_>>(),
            "counts": {
                "error": self.count(Severity::Error),
                "warning": self.count(Severity::Warning),
                "hint": self.count(Severity::Hint),
            },
            "points": self.points.iter().map(|p| p.to_string()).collect::<Vec<_>>(),
            "leftOut": self.left_out,
            "unseen": self.unseen,
            "notChecked": self.not_checked,
            "whyNotChecked": self.why_not_checked.iter().map(|(c, w)| (c.to_string(), json!(w))).collect::<serde_json::Map<_, _>>(),
        })
    }
}

/// `text` with its control characters escaped (`\\u{1b}`), for a terminal:
/// a message can carry what the application gave it (an exception's
/// text), which is not to move the cursor or recolour the report.
fn printable(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return text.into();
    }
    text.chars()
        .map(|c| {
            if c.is_control() {
                c.escape_default().to_string()
            } else {
                c.to_string()
            }
        })
        .collect::<String>()
        .into()
}

/// Where a severity's count is in [`Report::left_out_by`].
pub(crate) fn severity_index(s: Severity) -> usize {
    match s {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Hint => 2,
    }
}

/// A severity as a report writes it.
pub fn severity_word(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Hint => "hint",
    }
}

impl Report {
    /// The report for a person: the findings of each rule under the
    /// rule, with its severity, what to do and where the guide says
    /// more; each finding at its `file:line`, with what was measured and
    /// the points it shows at. `strip` is taken off the front of each
    /// place (the project's directory).
    pub fn by_rule(&self, strip: &str) -> String {
        let mut out = String::new();
        let mut codes: Vec<&'static str> = Vec::new();
        for f in &self.findings {
            if !codes.contains(&f.code) {
                codes.push(f.code);
            }
        }
        for code in codes {
            let mut of = self.of(code).peekable();
            let Some(first) = of.peek() else { continue };
            let rule = first.rule;
            let _ = writeln!(
                out,
                "{code} ({}): {}\n  fix: {}\n  guide: {}",
                severity_word(rule.severity),
                rule.rule,
                rule.fix,
                rule.guide()
            );
            for f in of {
                let place = f
                    .place
                    .as_deref()
                    .map(|p| place_words(p, &f.used_at, strip))
                    .unwrap_or_else(|| "(no source)".to_string());
                let _ = writeln!(out, "  {place}: {}", printable(&f.message));
                let mut more = Vec::new();
                if let Some(m) = &f.measured {
                    more.push(m.clone());
                }
                if let Some(l) = &f.locator {
                    more.push(l.clone());
                }
                if !f.points.is_empty() {
                    let points: Vec<String> = f.points.iter().map(ToString::to_string).collect();
                    more.push(format!("at {}", points.join("; ")));
                }
                if !more.is_empty() {
                    let _ = writeln!(out, "    {}", more.join(" | "));
                }
            }
        }
        if !self.unseen.is_empty() {
            let _ = writeln!(
                out,
                "Not audited: what the items of {} show; Ljós does not have the module, and \
                 they stand in as empty Items.",
                self.unseen.join(", ")
            );
        }
        // One line a reason, in the order the reasons first come.
        let mut reasons: Vec<&str> = Vec::new();
        for (_, why) in &self.why_not_checked {
            if !reasons.contains(why) {
                reasons.push(why);
            }
        }
        for why in reasons {
            let codes: Vec<&str> = self
                .why_not_checked
                .iter()
                .filter(|(_, w)| *w == why)
                .map(|(c, _)| *c)
                .collect();
            let _ = writeln!(out, "Not checked: {}; {why}.", codes.join(", "));
        }
        for entry in &self.ambiguous {
            let _ = writeln!(out, "Allow entry {entry}.");
        }
        if self.left_out > 0 {
            let _ = writeln!(out, "({} more not shown)", self.left_out);
        }
        out
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for finding in &self.findings {
            writeln!(f, "{finding}")?;
        }
        for entry in &self.ambiguous {
            writeln!(f, "Allow entry {entry}.")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::names_place;

    #[test]
    fn a_place_is_named_by_the_end_of_its_path() {
        let place = "file:///app/pages/Settings.qml:14:9";
        for at in [
            "Settings.qml",
            "Settings.qml:14",
            "Settings.qml:14:9",
            "pages/Settings.qml:14",
            "/app/pages/Settings.qml",
            "file:///app/pages/Settings.qml:14:9",
        ] {
            assert!(names_place(at, place), "{at}");
        }
        for at in [
            "",
            ":14",
            "ttings.qml",
            "Settings",
            "Settings.qml:1",
            "Settings.qml:14:90",
            "ages/Settings.qml",
            "other/Settings.qml",
        ] {
            assert!(!names_place(at, place), "{at}");
        }
    }
}
