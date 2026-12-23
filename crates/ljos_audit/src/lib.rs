//! The design audit (ARCHITECTURE.md section 14, "Audit lints", and the
//! design guardrails).
//!
//! [`audit`] looks at a mounted scene as it is laid out and drawn, the
//! way a user, an assistive technology and a keyboard meet it, and
//! reports each rule of `ljos_design` whose check is `Runtime` or `Both`
//! that the scene breaks: something to press that is off the window or
//! under something else, text cut off or too faint, a Tab order that
//! traps, a button with no name. [`rules::implemented`] lists the codes it
//! knows; their thresholds and wording are `ljos_design`'s.
//!
//! It runs only when asked (a test, `ljos audit`, the inspector's
//! `app_audit`), and looks at the scene under the settings of a
//! [`Matrix`]: as it is, or also in the other colour scheme, at high
//! contrast, with larger text and in a smaller window. Every setting it
//! changes it puts back; the scene is as it was afterwards, except that
//! what was animating when a full audit began has ended.
//!
//! Each finding names its rule, the item (role, name, a locator, the QML
//! file and line), where it is, what was measured, and the points of the
//! matrix where it shows.

mod acting;
mod apply;
mod cx;
mod finding;
mod focus_walk;
mod health;
mod matrix;
mod motion_watch;
mod pixels;
pub mod rules;
mod shift;
mod surfaces;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod used_at_tests;

use ljos_design::limits::{TARGET_MIN_DESKTOP, TARGET_MIN_TOUCH};
use ljos_engine::{Engine, ObjectId};
use ljos_quick::QuickScene;
use ljos_runtime::Time;

pub use finding::{Bounds, Finding, Report, names_place, severity_word};
pub use ljos_design::{Area, Rule, Severity};
pub use matrix::{Matrix, MatrixPoint, PointError, PointSize};
pub use shift::Placement;

/// What an audit was asked that it cannot do.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuditError {
    #[error(
        "`{0}` is neither a rule the audit checks nor an area (a11y, color, text, layout, \
         focus, motion, content, health)"
    )]
    UnknownRule(String),
}

/// What the audit holds an application to, and what it looks at.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// The least width and height of something to press, in logical
    /// pixels: `ljos_design::limits::TARGET_MIN_DESKTOP` with a pointer,
    /// `TARGET_MIN_TOUCH` under a finger.
    pub target_size: f64,
    /// The colour of the window where nothing is painted. `None`: white,
    /// or black when the colour scheme is dark.
    pub backdrop: Option<[u8; 3]>,
    /// The settings the scene is audited under.
    pub matrix: Matrix,
    /// The rules to check, by code or by area (`layout`); empty for all.
    pub rules: Vec<String>,
    /// At most this many findings are reported; the report says how many
    /// more there were.
    pub max_findings: Option<usize>,
    /// Only findings about this item and what is inside it, the popups
    /// it holds included; the rest of the scene is still looked at (what
    /// covers the item may be outside it). A finding about no item is
    /// about the whole scene, so it is left out.
    pub within: Option<ObjectId>,
    /// Where the scene had its items when it first came to rest, before
    /// application time passed; what moved since is a layout shift.
    /// `None`: the scene is looked at as one moment.
    pub before: Option<std::sync::Arc<Placement>>,
    /// Run the acting checks: they focus items, press keys, toggle
    /// controls and open popups, so the application's own handlers run,
    /// and what those do (save a file, send a message) is real. A host
    /// that owns the scene it audits turns them on; one auditing a
    /// running application turns them on only when its user asks. Off,
    /// [`Report::not_checked`] names the codes they would have checked.
    pub act: bool,
    /// The application's own clock, which its timers run on: given, and
    /// with [`Options::act`], the health checks let the application run
    /// on it for a few seconds of its time to see its heap and its frames
    /// ([`watch`]). Not given, [`Report::not_checked`] names those codes.
    pub clock: AppClock,
    /// The faults the scene is judged by are those filed after this many
    /// ([`Engine::faults_reported`]): a host that makes scenes one after
    /// another in one engine gives the count from before each, so one
    /// scene's fault is not a later one's. 0: every fault.
    pub faults_after: u64,
}

/// The clock an application's timers run on, for [`Options::clock`].
#[derive(Clone, Debug, Default)]
pub struct AppClock(pub Option<ljos_runtime::VirtualClock>);

impl PartialEq for AppClock {
    /// The same clock: clones of one timeline.
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => a.same_timeline(b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl From<ljos_runtime::VirtualClock> for AppClock {
    fn from(clock: ljos_runtime::VirtualClock) -> Self {
        AppClock(Some(clock))
    }
}

/// Starts recording what the application's turns do, for the health
/// checks to judge: call it before the application loads, so its startup
/// is judged too, and the recording stays on. An audit of an engine that
/// was not watched (a live host's) records only its own run, and turns the
/// recording off again: each audit then judges what it ran, not what came
/// long before it, and the turns between audits pay nothing for it.
pub fn watch(engine: &Engine) {
    engine.record_turns(true);
}

/// The one rule that reads the machine's clock. Every other finding of a
/// scene is the same on every machine; a report of an application in
/// another process, whose clock a test cannot give it
/// ([`steady_turns`]), is held to all of them but this.
pub const WALL_CLOCK_RULE: &str = "health-turn-slow";

/// Times `engine`'s turns on a clock that only the caller moves, and gives
/// it. For a test that holds a scene to a clean report, or to an exact
/// list of findings: `health-turn-slow` ([`WALL_CLOCK_RULE`]) stays on, and
/// a turn takes no time unless the test moves the clock in it, so the
/// report does not depend on how fast the machine is or what else it runs.
/// Call it before the application loads: its startup is judged too.
///
/// That a scene's script is light is still judged, by
/// `health-turn-over-budget`, which counts the script's work.
pub fn steady_turns(engine: &Engine) -> ljos_runtime::VirtualClock {
    let clock = ljos_runtime::VirtualClock::new();
    engine.set_turn_clock(Some(std::rc::Rc::new(clock.clone())));
    clock
}

impl Options {
    /// A pointer and a keyboard, the scene as it is.
    pub fn desktop() -> Self {
        Options {
            target_size: f64::from(TARGET_MIN_DESKTOP),
            backdrop: None,
            matrix: Matrix::Current,
            rules: Vec::new(),
            max_findings: None,
            within: None,
            before: None,
            // DECISION: on for the library, whose caller owns the scene
            // (a test, a fixture, `ljos audit`'s own instance); a live
            // host (app_audit, the observer) turns it off.
            act: true,
            clock: AppClock::default(),
            faults_after: 0,
        }
    }

    /// A finger.
    pub fn mobile() -> Self {
        Options {
            target_size: f64::from(TARGET_MIN_TOUCH),
            ..Options::desktop()
        }
    }

    /// Only these rules or areas. `Err` names one that is neither.
    pub fn only(mut self, rules: &[impl AsRef<str>]) -> Result<Self, AuditError> {
        for r in rules {
            let r = r.as_ref();
            let known = rules::implemented().contains(&r) || area_named(r);
            if !known {
                return Err(AuditError::UnknownRule(r.to_string()));
            }
            self.rules.push(r.to_string());
        }
        Ok(self)
    }

    fn wants(&self, code: &str) -> bool {
        if self.rules.is_empty() {
            return true;
        }
        let area = ljos_design::rule(code).map(|r| area_word(r.area));
        self.rules
            .iter()
            .any(|r| r == code || Some(r.as_str()) == area)
    }
}

impl Default for Options {
    fn default() -> Self {
        Options::desktop()
    }
}

/// An area as serde writes it, and as the codes of all but `meta` (whose
/// rules are about the checks, `lint-*`) begin with it.
pub fn area_word(area: Area) -> &'static str {
    match area {
        Area::A11y => "a11y",
        Area::Color => "color",
        Area::Text => "text",
        Area::Layout => "layout",
        Area::Focus => "focus",
        Area::Motion => "motion",
        Area::Content => "content",
        Area::Health => "health",
        Area::Meta => "meta",
    }
}

fn area_named(name: &str) -> bool {
    ljos_design::RULES.iter().any(|r| area_word(r.area) == name)
}

/// The findings at the scene as it is now, and the time the scene's
/// clock reached while the acting checks looked.
fn run_checks(
    engine: &Engine,
    scene: &mut QuickScene,
    now: Time,
    options: &Options,
) -> (Vec<Finding>, Time) {
    let mut cx = cx::Cx::new(engine, scene, options);
    for check in rules::CHECKS {
        if check.codes.iter().any(|c| options.wants(c)) {
            (check.run)(&mut cx);
        }
    }
    let mut out = cx.out;
    // What the scene does when acted on, after what it shows as it is.
    let (acted, now) = acting::run(engine, scene, now, options);
    out.extend(acted);
    out.retain(|f| {
        options.wants(f.code)
            && options
                .within
                .is_none_or(|root| f.item.is_some_and(|i| cx::belongs_to(engine, i, root)))
    });
    (out, now)
}

/// Adds what was found at `point` to `all`: a finding that showed at an
/// earlier point too gets this point added instead of a second copy.
fn merge(all: &mut Vec<Finding>, found: Vec<Finding>, point: MatrixPoint, many: bool) {
    for mut f in found {
        if !many {
            all.push(f);
            continue;
        }
        let same = all.iter_mut().find(|g| {
            g.code == f.code
                && g.item == f.item
                && g.place == f.place
                && (f.item.is_some() || g.message == f.message)
                && !g.points.contains(&point)
        });
        match same {
            Some(g) => g.points.push(point),
            None => {
                f.points = vec![point];
                all.push(f);
            }
        }
    }
}

/// Audits the scene at `now` (the host's clock, as for
/// [`QuickScene::frame`]) at each point of `options.matrix`. The acting
/// checks frame the scene later than `now`; each point after them goes on
/// from the time they reached, and [`Report::until`] says the last.
///
/// The accessibility tree is what the audit reads, so it is turned on for
/// the length of the audit when it is off, and a frame is run when the
/// scene has none to show or is waiting for one.
pub fn audit(engine: &Engine, scene: &mut QuickScene, now: Time, options: &Options) -> Report {
    let watched = engine.recorded_turns().is_some();
    watch(engine);
    let was_active = scene.accessibility_active();
    if !was_active {
        scene.set_accessibility_active(engine, true);
    }
    if !was_active || scene.needs_frame() || scene.snapshot().is_none() {
        scene.frame(engine, now);
    }
    let points = options.matrix.points();
    // Findings say their points unless the audit was of the scene as it
    // is alone, where there is nothing to tell apart.
    let many = points.len() > 1 || points.first().is_some_and(|p| !p.is_current());
    let mut findings = Vec::new();
    let mut audited = Vec::new();
    let mut held = None;
    // The scene's clock only goes forwards: what a point starts after the
    // acting checks let time pass runs from where they left it.
    let mut at = now;
    // The earlier placement is of the scene as it is: at another font
    // scale or window size everything is somewhere else, which is the
    // other setting and not a shift.
    let applied = Options {
        before: None,
        ..options.clone()
    };
    // What a check that panics leaves is put back all the same, and the
    // panic goes on.
    let walked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut seen = Vec::new();
        for (i, point) in points.into_iter().enumerate() {
            // The scene as it is needs nothing put in or back.
            if i == 0 && point.is_current() {
                let (found, reached) = run_checks(engine, scene, at, options);
                at = reached;
                merge(&mut findings, found, point, many);
                audited.push(point);
                continue;
            }
            let h = held.get_or_insert_with(|| {
                let h = apply::hold(engine, scene);
                if audited.first().is_some_and(MatrixPoint::is_current) {
                    seen.push(h.current());
                }
                h
            });
            let to = apply::resolve(engine, scene, h, &point);
            if seen.contains(&to) {
                continue;
            }
            seen.push(to);
            at = apply::apply(engine, scene, at, h, &to);
            let (found, reached) = run_checks(engine, scene, at, &applied);
            at = reached;
            merge(&mut findings, found, point, many);
            audited.push(point);
        }
    }));
    if let Some(h) = held {
        at = apply::restore(engine, scene, at, h);
    }
    // How the application runs, once: what the checks above set off is
    // part of it.
    let ran = walked.is_ok().then(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            health::run(engine, scene, at, options)
        }))
    });
    if !was_active {
        scene.set_accessibility_active(engine, false);
    }
    if !watched {
        engine.record_turns(false);
    }
    if let Err(panic) = walked {
        std::panic::resume_unwind(panic);
    }
    let mut why_not = acts_not_checked(options);
    match ran {
        Some(Ok(health)) => {
            at = health.until;
            findings.extend(health.found.into_iter().filter(|f| {
                options.wants(f.code)
                    && options
                        .within
                        .is_none_or(|root| f.item.is_some_and(|i| cx::belongs_to(engine, i, root)))
            }));
            why_not.extend(health.not_checked);
        }
        Some(Err(panic)) => std::panic::resume_unwind(panic),
        None => {}
    }
    why_not.retain(|(c, _)| options.wants(c));
    why_not.sort_unstable();
    why_not.dedup_by_key(|(c, _)| *c);
    let not_checked = why_not.iter().map(|(c, _)| *c).collect();
    let mut left_out = 0;
    let mut left_out_by = [0; 3];
    if let Some(max) = options.max_findings
        && findings.len() > max
    {
        left_out = findings.len() - max;
        for f in &findings[max..] {
            left_out_by[finding::severity_index(f.severity())] += 1;
        }
        findings.truncate(max);
    }
    Report {
        findings,
        points: audited,
        left_out,
        left_out_by,
        unseen: engine.stood_in_modules(),
        until: at,
        not_checked,
        why_not_checked: why_not,
        ambiguous: Vec::new(),
    }
}

/// The codes of the acting checks, with why, when `options` did not let
/// them act. A code a reading check reports too is checked all the same:
/// acting only looks again at what that check could not settle alone.
fn acts_not_checked(options: &Options) -> Vec<(&'static str, &'static str)> {
    if options.act {
        return Vec::new();
    }
    rules::acting_only()
        .into_iter()
        .map(|c| (c, NOT_ACTING))
        .collect()
}

/// Why the acting checks were not run.
const NOT_ACTING: &str = "these checks press keys, toggle controls and run the application's \
                          handlers, which this audit was not asked to do";
