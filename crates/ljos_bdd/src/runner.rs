//! Wires the World, steps, filter and writers together.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use cucumber::{World as _, WriterExt as _, writer};
use futures::FutureExt as _;

use crate::{
    backend::BackendMode,
    filter::{BacklogFilter, LOWERED, Selection, for_oracle},
    watchdog::{Watchdog, watched_steps},
    world::LjosWorld,
};

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root exists")
}

pub(crate) fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| workspace_root().join("target"), PathBuf::from)
}

/// Where JUnit goes (ARCHITECTURE.md §18.3).
#[must_use]
pub fn junit_path() -> PathBuf {
    target_dir().join("features/junit.xml")
}

/// Whether a scenario changes files under the running application. Only
/// then is what a reload needs noted, as only a development build notes
/// it. `LJOS_BDD_RELOAD_TRACKING=1` notes it for every scenario: a run of
/// the whole ledger that way shows that noting changes nothing else.
fn changes_files(
    feature: &gherkin::Feature,
    rule: Option<&gherkin::Rule>,
    scenario: &gherkin::Scenario,
) -> bool {
    let backgrounds = [
        feature.background.as_ref(),
        rule.and_then(|r| r.background.as_ref()),
    ];
    std::env::var_os("LJOS_BDD_RELOAD_TRACKING").is_some_and(|v| v == "1")
        || backgrounds
            .into_iter()
            .flatten()
            .flat_map(|b| &b.steps)
            .chain(&scenario.steps)
            .any(|s| {
                let text = s.value.as_str();
                text.contains("reload")
                    || text == "the files are watched"
                    || (text.starts_with("the image file ") && text.contains(" is saved as "))
                    || (text.starts_with("the theme file ")
                        && (text.ends_with(" is changed to:") || text.ends_with(" is removed")))
                    || (text.starts_with("the file ")
                        && (text.ends_with(" is changed to:")
                            || text.ends_with(" is saved and closed as:")
                            || text.ends_with(" is removed")
                            || text.ends_with(" by a save that has not finished")))
            })
}

/// How long closing web pages and shutting CEF down may take at the end.
const SHUTDOWN_DEADLINE: std::time::Duration = std::time::Duration::from_secs(60);

/// Where a scenario with these tags runs: an `@android` one that names no
/// other surface runs on the phone when there is one.
fn surface_of(tags: &[String], phone: bool) -> crate::backend::Surface {
    use crate::backend::Surface;
    let has = |t: &str| tags.iter().any(|tag| tag == t);
    if has("desktop") {
        Surface::Desktop
    } else if phone && has("android") && !has("headless") {
        Surface::Phone
    } else {
        Surface::Headless
    }
}

/// Writes how many scenarios the run started to the file `LJOS_BDD_RAN_FILE`
/// names, when it names one: what `features:desktop` reads to fail a run
/// whose selection kept no scenario.
fn write_ran(ran: usize) {
    let Some(path) = std::env::var_os(RAN_FILE_ENV) else {
        return;
    };
    if let Err(why) = fs::write(&path, format!("{ran}\n")) {
        panic!(
            "{RAN_FILE_ENV}: cannot write {}: {why}",
            Path::new(&path).display()
        );
    }
}

/// The variable naming the file [`run`] writes its count of started scenarios to.
pub const RAN_FILE_ENV: &str = "LJOS_BDD_RAN_FILE";

/// Run the ledger and return whether every selected scenario passed.
///
/// Every scenario has a deadline (`LJOS_BDD_SCENARIO_DEADLINE`, see
/// [`crate::watchdog`]); one that runs past it ends the process.
///
/// # Panics
/// When `LJOS_BDD_BACKEND` or `LJOS_BDD_SCENARIO_DEADLINE` is invalid, or the report file or
/// the [`RAN_FILE_ENV`] file cannot be written.
pub fn run() -> bool {
    let mode = BackendMode::from_env();
    // Without Ljós in the run, a scenario that Qt cannot see has nothing to run on.
    let mut selection = Selection {
        require_tag: (mode == BackendMode::Qt).then(|| "qt-parity".to_owned()),
        oracle_only: mode == BackendMode::Qt,
        ..Selection::default()
    };
    // The desktop surface is Ljós on the desktop sandbox; without one its
    // scenarios are left out, and the run says why.
    #[cfg(not(target_os = "linux"))]
    if mode != BackendMode::Qt {
        eprintln!("@desktop scenarios not run: the desktop sandbox is a Wayland compositor");
    }
    #[cfg(target_os = "linux")]
    if mode != BackendMode::Qt {
        match crate::backend::desktop::unavailable() {
            None => selection.surfaces.push("desktop".into()),
            // Empty when none was selected.
            Some(why) if why.is_empty() => {}
            Some(why) => eprintln!("@desktop scenarios not run: {why}"),
        }
    }
    // The phone is the device `mise run features:android` names; without
    // one the `@android` scenarios are left out, as they always were.
    let phone = mode != BackendMode::Qt && crate::backend::android::device().is_some();
    if phone {
        selection.surfaces.push("android".into());
    }
    // A page needs a web engine: Qt's always has one; Ljós's is a feature
    // of the build and a runtime beside it.
    if mode == BackendMode::Qt {
        selection.surfaces.push("chromium".into());
    } else {
        // Pages of a test keep nothing where the user's apps do.
        if std::env::var_os("LJOS_WEBENGINE_ROOT").is_none() {
            let root =
                std::env::temp_dir().join(format!("ljos-bdd-webengine-{}", std::process::id()));
            // SAFETY: no other thread runs yet.
            unsafe { std::env::set_var("LJOS_WEBENGINE_ROOT", root) };
        }
        match ljos_webengine::unavailable() {
            None => selection.surfaces.push("chromium".into()),
            Some(why) => eprintln!("@chromium scenarios not run: {why}"),
        }
    }
    let junit = junit_path();
    fs::create_dir_all(junit.parent().expect("junit has a parent"))
        .expect("create target/features");
    let file = fs::File::create(&junit).expect("create junit.xml");

    // JUnit is not a Stats writer, so only the console side feeds the exit code.
    let console = writer::Basic::raw(std::io::stdout(), writer::Coloring::Auto, 0).summarized();
    let junit_out = writer::JUnit::for_tee(file, 0)
        .discard_stats_writes()
        .discard_arbitrary_writes();
    let dog = match crate::watchdog::timeout_from_env() {
        Ok(Some(deadline)) => Watchdog::start(deadline, &workspace_root()),
        Ok(None) => Watchdog::off(),
        Err(why) => panic!("{why}"),
    };
    crate::watchdog::report_when_stopped(&dog);
    let writer = console.tee::<LjosWorld, _>(junit_out).normalized();
    let hook = dog.clone();
    // The scenarios that started, for LJOS_BDD_RAN_FILE: a filter that keeps
    // none passes the run, which a task that exists to run some must not.
    let ran = Arc::new(AtomicUsize::new(0));
    let started = Arc::clone(&ran);
    let result = futures::executor::block_on(
        LjosWorld::cucumber::<PathBuf>()
            .with_parser(BacklogFilter::new(
                cucumber::parser::Basic::new(),
                selection,
            ))
            .with_writer(writer)
            .steps(watched_steps::<LjosWorld>(&dog))
            .max_concurrent_scenarios(1)
            .fail_on_skipped()
            .before(move |feature, rule, scenario, world| {
                started.fetch_add(1, Ordering::Relaxed);
                hook.scenario(feature, rule, scenario);
                // The wait is the process's, not the scenario's: one at a
                // time (above) keeps a scenario's wait its own.
                ljos_webengine::set_profile_wait(None);
                ljos_webengine::hold_new_profiles(false);
                let tags: Vec<String> = feature
                    .tags
                    .iter()
                    .chain(rule.iter().flat_map(|r| &r.tags))
                    .chain(&scenario.tags)
                    .cloned()
                    .collect();
                world.prepare(for_oracle(&tags), surface_of(&tags, phone));
                world.set_feature(feature.path.clone());
                if changes_files(feature, rule, scenario) {
                    world.watch_files();
                }
                if tags.iter().any(|t| t == LOWERED) {
                    world.lower_files();
                }
                async {}.boxed_local()
            })
            // A panic here fails the scenario (cucumber counts a failed
            // `after` hook), which is how a phone left otherwise than it
            // was found is told.
            .after(|_, _, _, _, world| {
                let put_back = world.map_or(Ok(()), |w| w.put_back());
                async move {
                    if let Err(why) = put_back {
                        panic!("the scenario's changes were not put back: {why}");
                    }
                }
                .boxed_local()
            })
            .run(workspace_root().join("features")),
    );
    // Pages still open close before the process ends, or CEF's threads
    // keep it from ending. The deadline covers the exit too: the watchdog
    // is kept until the process has gone.
    dog.phase(
        "closing web pages, shutting the web engine down and exiting",
        SHUTDOWN_DEADLINE,
    );
    ljos_webengine::shutdown();
    std::mem::forget(dog);
    write_ran(ran.load(Ordering::Relaxed));
    use cucumber::writer::Stats as _;
    !result.execution_has_failed() && result.parsing_errors() == 0
}
