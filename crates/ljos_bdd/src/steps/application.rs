//! What the application written around the QML does: windows of its own,
//! models written in Rust, files watched on disk, faults in native code, and
//! being opened again or asked to quit.

use cucumber::{given, then, when};
use gherkin::Step;
use regex::Regex;

use crate::backend::BackendError;
use crate::world::LjosWorld;

use super::{StepResult, docstring};

// Before the QML: what nothing reads is not worked out, as in an
// application `ljos run` runs.
#[given("the application works out a binding only when it is read")]
fn bindings_when_read(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.application()?.bindings_when_read())
}

// Before the QML: the script heap's limit, in place of the one the
// machine's memory gives.
#[given(regex = r"^the script heap is limited to (\d+) MiB$")]
fn script_heap_limited(w: &mut LjosWorld, mib: usize) -> StepResult {
    w.each(|b| b.application()?.script_heap_limit(mib * 1024 * 1024))
}

// Before the QML: a worker's message that runs past the limit is
// interrupted as the worker's fault.
#[given(regex = r"^the worker time limit is (\d+) milliseconds$")]
fn worker_time_limit(w: &mut LjosWorld, ms: u64) -> StepResult {
    w.each(|b| b.application()?.worker_time_limit(ms))
}

// Before the QML: the files under a directory are one plugin, held to the
// default part of the script heap or to a quota of its own.
#[given(regex = r#"^the files under "([^"]+)" are a plugin$"#)]
fn files_are_a_plugin(w: &mut LjosWorld, dir: String) -> StepResult {
    w.each(|b| b.application()?.plugin_under(&dir, None))
}

#[given(regex = r#"^the files under "([^"]+)" are a plugin held to (\d+) MiB of script heap$"#)]
fn files_are_a_plugin_held_to(w: &mut LjosWorld, dir: String, mib: usize) -> StepResult {
    w.each(|b| b.application()?.plugin_under(&dir, Some(mib * 1024 * 1024)))
}

// Before the QML: a model the application writes in Rust. The table has
// a `folder` and a `name` column; an empty folder is the top.
#[given(
    regex = r#"^a tree model "([^"]+)" that reads a folder's rows (\d+) ms after a view asks for them:$"#
)]
fn lazy_tree(w: &mut LjosWorld, name: String, delay: u64, step: &Step) -> StepResult {
    let table = step
        .table
        .as_ref()
        .ok_or_else(|| "the step needs a table of folder and name".to_owned())?;
    let rows: Vec<(String, String)> = table
        .rows
        .iter()
        .skip(1)
        .map(|r| (r[0].clone(), r[1].clone()))
        .collect();
    w.each(|b| b.application()?.lazy_tree(&name, delay, &rows))
}

// Before the QML: a list model the application writes in Rust, read a
// page at a time.
#[given(
    regex = r#"^a list model "([^"]+)" of (\d+) rows that reads (\d+) at a time, (\d+) ms after a view asks for more$"#
)]
fn paged_model(
    w: &mut LjosWorld,
    name: String,
    total: usize,
    page: usize,
    delay: u64,
) -> StepResult {
    w.each(|b| b.application()?.paged_model(&name, total, page, delay))
}

// Before the QML: as on a desktop, where every `Window` is a platform
// window.
#[given("each Window has a platform window of its own")]
fn windows_of_their_own(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.application()?.windows_of_their_own())
}

#[then(regex = r#"^the application's windows are "([^"]*)"$"#)]
fn application_windows(w: &mut LjosWorld, names: String) -> StepResult {
    let want = list(&names);
    w.each(|b| {
        let have = b.application()?.application_windows()?;
        if have == want {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the application's windows are {have:?}, not {want:?}"
            )))
        }
    })
}

#[when(regex = r#"^the file "([^"]+\.(?:qml|ljos))" is opened in a window of its own$"#)]
fn file_opened_in_window(w: &mut LjosWorld, name: String) -> StepResult {
    let files = w.staged()?;
    w.each(|b| b.application()?.open_window(&files, &name))
}

#[when(
    regex = r#"^the application puts an object of "([^"]+\.(?:qml|ljos))" in the window of "([^"]+)"$"#
)]
fn put_in_window(w: &mut LjosWorld, name: String, old: String) -> StepResult {
    w.each(|b| {
        b.application()?
            .put_in_window(&name, &old)?
            .map_err(|why| BackendError::Failed(format!("the window refused {name}: {why}")))
    })
}

#[then(
    regex = r#"^the application cannot put an object of "([^"]+\.(?:qml|ljos))" in the window of "([^"]+)"$"#
)]
fn cannot_put_in_window(w: &mut LjosWorld, name: String, old: String) -> StepResult {
    // Only the window refusing it counts: an object that could not be
    // made, its file missing say, was never offered to the window.
    w.each(|b| match b.application()?.put_in_window(&name, &old)? {
        Ok(()) => Err(BackendError::Failed(format!(
            "an object of {name} was put in the window of {old:?}"
        ))),
        Err(_) => Ok(()),
    })
}

/// `""` is no names.
fn list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

#[when(regex = r#"^the application watches the roots "([^"]+)" for the entries "([^"]+)"$"#)]
fn watches_roots(w: &mut LjosWorld, roots: String, entries: String) -> StepResult {
    let (roots, entries) = (list(&roots), list(&entries));
    w.each(|b| b.application()?.watch_roots(&roots, &entries))
}

#[given(regex = r#"^the application has watched the roots "([^"]+)" for the entries "([^"]+)"$"#)]
fn has_watched_roots(w: &mut LjosWorld, roots: String, entries: String) -> StepResult {
    watches_roots(w, roots, entries)
}

#[rustfmt::skip]
#[when(regex = r#"^the application watches the roots "([^"]+)" for the entries "([^"]+)" with the module "([^"]+)" aliased to "([^"]+)"$"#)]
fn watches_roots_aliased(
    w: &mut LjosWorld,
    roots: String,
    entries: String,
    module: String,
    dir: String,
) -> StepResult {
    let (roots, entries) = (list(&roots), list(&entries));
    let aliases = [(module, dir)];
    w.each(|b| b.application()?.watch_roots_aliased(&roots, &entries, &aliases))
}

#[rustfmt::skip]
#[when(regex = r#"^the application is asked to watch the roots "([^"]+)" for the entries "([^"]+)" with the module "([^"]+)" aliased to "([^"]+)"$"#)]
fn asked_to_watch_roots_aliased(
    w: &mut LjosWorld,
    roots: String,
    entries: String,
    module: String,
    dir: String,
) -> StepResult {
    let (roots, entries) = (list(&roots), list(&entries));
    let aliases = [(module, dir)];
    let mut refusals = Vec::new();
    w.each(|b| match b.application()?.watch_roots_aliased(&roots, &entries, &aliases) {
        Ok(()) => Err(BackendError::Failed("the application watched the roots".into())),
        Err(BackendError::Failed(why)) => {
            refusals.push(why);
            Ok(())
        }
        Err(e) => Err(e),
    })?;
    w.set_refusals(refusals);
    Ok(())
}

#[then(regex = r#"^the application is refused with a message that mentions "([^"]*)"$"#)]
#[then(regex = r#"^the message mentions "([^"]*)"$"#)]
fn refusal_message_mentions(w: &mut LjosWorld, text: String) -> StepResult {
    let refusals = w.refusals();
    if refusals.is_empty() {
        return Err("the application was refused nothing".into());
    }
    match refusals.iter().find(|why| !why.contains(&text)) {
        Some(why) => Err(format!("the refusal does not mention {text:?}: {why}")),
        None => Ok(()),
    }
}

#[when(regex = r#"^the file "([^"]+)" is saved on disk as:$"#)]
fn saved_on_disk(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let text = docstring(step)?;
    w.each(|b| b.application()?.save_on_disk(&name, Some(&text)))
}

#[when(regex = r#"^the file "([^"]+)" is removed from disk$"#)]
fn removed_from_disk(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| b.application()?.save_on_disk(&name, None))
}

#[when(
    regex = r#"^the file "([^"]+\.(?:qml|ljos))" is opened in a window of its own, given a Document titled "([^"]*)"$"#
)]
fn file_opened_in_window_given(w: &mut LjosWorld, name: String, title: String) -> StepResult {
    w.each(|b| b.application()?.open_window_given(&name, &title))
}

#[then(regex = r#"^the Document the application gave is titled "([^"]*)"$"#)]
fn given_document_titled(w: &mut LjosWorld, title: String) -> StepResult {
    w.each(|b| {
        let now = b.application()?.given_title()?;
        if now == title {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the Document is titled {now:?}, not {title:?}"
            )))
        }
    })
}

//
// Faults and the boundaries that contain them are Ljós's own; the oracle
// has nothing to compare with.

#[when(regex = r#"^a native handler of "([^"]+)" panics with "([^"]*)"$"#)]
fn native_handler_panics(w: &mut LjosWorld, object: String, message: String) -> StepResult {
    w.each(|b| b.application()?.panic_in(&object, &message))
}

// Workers and their faults are Ljós's own: Qt's worker of a script that
// never returns spins on, and Qt has no fault to give a worker.

#[when(regex = r#"^the worker of "([^"]+)" panics with "([^"]*)"$"#)]
fn worker_panics(w: &mut LjosWorld, object: String, message: String) -> StepResult {
    w.each(|b| b.application()?.panic_worker(&object, &message))
}

#[then(regex = r"^the application runs (no|\d+) workers?$")]
fn application_runs_workers(w: &mut LjosWorld, count: String) -> StepResult {
    let want: usize = match count.as_str() {
        "no" => 0,
        n => n.parse().map_err(|e| format!("bad count {n:?}: {e}"))?,
    };
    w.each(|b| match b.application()?.running_workers()? {
        got if got == want => Ok(()),
        got => Err(BackendError::Failed(format!(
            "the application runs {got} workers, not {want}"
        ))),
    })
}

#[then("the application has no fault")]
fn no_application_fault(w: &mut LjosWorld) -> StepResult {
    w.each(|b| match b.application()?.application_fault()? {
        None => Ok(()),
        Some(f) => Err(BackendError::Failed(format!(
            "the application has a {} fault: {}",
            f.kind, f.message
        ))),
    })
}

#[then(regex = r#"^the application fault is an? "([^"]+)" matching "([^"]+)"$"#)]
fn application_fault_is(w: &mut LjosWorld, kind: String, pattern: String) -> StepResult {
    let re = Regex::new(&pattern).map_err(|e| format!("bad pattern {pattern:?}: {e}"))?;
    w.each(|b| match b.application()?.application_fault()? {
        Some(f) if f.kind == kind && re.is_match(&f.message) => Ok(()),
        Some(f) => Err(BackendError::Failed(format!(
            "the application fault is a {:?}: {:?}; expected a {kind:?} matching {pattern:?}",
            f.kind, f.message
        ))),
        None => Err(BackendError::Failed("the application has no fault".into())),
    })
}

#[when(regex = r"^the application is opened again$")]
fn reopened(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.application()?.reopen())
}

#[when(regex = r"^the application ends$")]
fn application_ends(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.application()?.end())
}

// As `ljos run app.qml -- <arguments>` says them: split at spaces.
#[given(regex = r#"^the application is started with the arguments "([^"]*)"$"#)]
fn started_with(w: &mut LjosWorld, arguments: String) -> StepResult {
    let arguments: Vec<String> = arguments.split_whitespace().map(str::to_owned).collect();
    w.each(|b| b.application()?.started_with(&arguments))
}

#[then(regex = r"^the application was (not )?asked to quit$")]
fn asked_to_quit(w: &mut LjosWorld, not: String) -> StepResult {
    let want = not.is_empty();
    w.each(|b| match b.application()?.quit_requested()? {
        asked if asked == want => Ok(()),
        true => Err(BackendError::Failed(
            "the application was asked to quit".into(),
        )),
        false => Err(BackendError::Failed(
            "the application was not asked to quit".into(),
        )),
    })
}
