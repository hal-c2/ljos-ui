//! The variables mise sets for the task it runs, which the suite has when
//! `mise run features:…` runs it, and those cargo sets for the package it
//! tests. A command a scenario authors is given neither
//! (features/tooling/authored-commands.feature).
//!
//! An authored task reads them as its own: `mise-tasks/_lib/env.sh` takes
//! `MISE_ORIGINAL_CWD` for where it was asked to run while `MISE_TASK_FILE`
//! is one of this repository's tasks, so `.` would be where the suite's task
//! was started and not the scenario's directory, and a `usage_` variable
//! would be an argument the author never gave. The rest of mise's variables
//! (`MISE_DATA_DIR`, `MISE_ENV`, an activated shell's `__MISE_*`) are the
//! developer's configuration of mise, which a task that runs `mise exec`
//! needs to find the same tools, so they stay.
//!
//! `cargo test` runs the suite with `CARGO_PKG_NAME`, `CARGO_MANIFEST_DIR`
//! and the rest of its package. `ring`'s build script asks to be run again
//! when those change, so a bundle that had them built `ring` and all that
//! depends on it, the runtime with them, a second time inside a scenario's
//! deadline.

use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    path::Path,
    process::Command,
};

/// Whether `name` is one mise sets for the task it is running: where it was
/// started, which task it is, where its configuration is, and an argument
/// it was given.
fn of_the_task(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    matches!(
        name,
        "MISE_ORIGINAL_CWD" | "MISE_CONFIG_ROOT" | "MISE_PROJECT_ROOT"
    ) || name.starts_with("MISE_TASK_")
        || name.starts_with("usage_")
}

/// Whether `name` is one cargo sets for the package whose test it runs. An
/// author's own settings of cargo (`CARGO_HOME`, `CARGO_TARGET_DIR`,
/// `CARGO_BUILD_*`) are not.
fn of_the_test(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    matches!(name, "CARGO_MANIFEST_DIR" | "CARGO_MANIFEST_PATH") || name.starts_with("CARGO_PKG_")
}

/// Gives `command` the suite's environment, as `runner` adds to the one
/// this process has, without the variables of the suite's task and test.
pub(super) fn as_the_author(command: &mut Command, runner: &BTreeMap<String, String>) {
    for (name, value) in runner {
        command.env(name, value);
    }
    leave_out(command, runner.keys().map(OsString::from));
}

/// Takes the variables of the suite's task and test away from a command it
/// runs for itself, on a path of its own (a set the bundle lays out).
pub(super) fn not_the_suites(command: &mut Command) {
    leave_out(command, std::iter::empty());
}

fn leave_out(command: &mut Command, also: impl Iterator<Item = OsString>) {
    let names: Vec<OsString> = std::env::vars_os()
        .map(|(name, _)| name)
        .chain(also)
        .filter(|name| of_the_task(name) || of_the_test(name))
        .collect();
    for name in names {
        command.env_remove(name);
    }
}

/// What mise sets for `task` of the repository at `root` (`features:changed`
/// is `mise-tasks/features/changed`, a directory's task its `_default`),
/// started in `started_in`.
///
/// # Errors
/// The repository has no such task.
pub(super) fn variables(
    root: &Path,
    task: &str,
    started_in: &Path,
) -> Result<BTreeMap<String, String>, String> {
    let path = root.join("mise-tasks").join(task.replace(':', "/"));
    let file = if path.is_dir() {
        path.join("_default")
    } else {
        path
    };
    if task.contains("..") || !file.is_file() {
        return Err(format!("the repository has no task {task:?}"));
    }
    let file = file
        .canonicalize()
        .map_err(|e| format!("cannot find the task {task:?}: {e}"))?;
    let root = root
        .canonicalize()
        .map_err(|e| format!("cannot find the repository: {e}"))?;
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let dir = file.parent().map(text).unwrap_or_default();
    Ok(BTreeMap::from([
        ("MISE_ORIGINAL_CWD".to_owned(), text(started_in)),
        ("MISE_CONFIG_ROOT".to_owned(), text(&root)),
        ("MISE_PROJECT_ROOT".to_owned(), text(&root)),
        ("MISE_TASK_NAME".to_owned(), task.to_owned()),
        ("MISE_TASK_FILE".to_owned(), text(&file)),
        ("MISE_TASK_DIR".to_owned(), dir),
    ]))
}

/// The variable mise sets for an argument or flag `name` of a task:
/// `usage_` and the name, with `-` as `_`.
pub(super) fn argument(name: &str) -> String {
    format!("usage_{}", name.replace('-', "_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tasks_own_variables_are_left_out_and_the_developers_mise_stays() {
        for name in [
            "MISE_ORIGINAL_CWD",
            "MISE_CONFIG_ROOT",
            "MISE_PROJECT_ROOT",
            "MISE_TASK_NAME",
            "MISE_TASK_FILE",
            "MISE_TASK_DIR",
            "MISE_TASK_PGID_MANAGED",
            "usage_base",
        ] {
            assert!(of_the_task(OsStr::new(name)), "{name} is the task's");
        }
        for name in [
            "MISE_DATA_DIR",
            "MISE_CONFIG_DIR",
            "MISE_ENV",
            "MISE_SHELL",
            "__MISE_DIFF",
            "PATH",
        ] {
            assert!(!of_the_task(OsStr::new(name)), "{name} is the developer's");
        }
    }

    #[test]
    fn the_tested_packages_variables_are_left_out_and_cargos_settings_stay() {
        for name in [
            "CARGO_MANIFEST_DIR",
            "CARGO_MANIFEST_PATH",
            "CARGO_PKG_NAME",
            "CARGO_PKG_VERSION_PRE",
        ] {
            assert!(of_the_test(OsStr::new(name)), "{name} is the test's");
        }
        for name in [
            "CARGO",
            "CARGO_HOME",
            "CARGO_TARGET_DIR",
            "CARGO_BUILD_TARGET",
        ] {
            assert!(!of_the_test(OsStr::new(name)), "{name} is the author's");
        }
    }

    /// `cargo test` gives this very test its package's variables.
    #[test]
    fn a_bundle_the_suite_runs_has_none_of_this_packages_variables() {
        let mut command = Command::new("true");
        not_the_suites(&mut command);
        let envs: BTreeMap<_, _> = command.get_envs().collect();
        for (name, _) in std::env::vars_os().filter(|(name, _)| of_the_test(name)) {
            assert_eq!(envs.get(name.as_os_str()), Some(&None), "{name:?}");
        }
    }

    #[test]
    fn the_runners_variables_of_its_task_are_taken_away_and_the_rest_given() {
        let mut command = Command::new("true");
        let runner = BTreeMap::from([
            ("MISE_ORIGINAL_CWD".to_owned(), "/elsewhere".to_owned()),
            ("usage_project".to_owned(), "elsewhere".to_owned()),
            ("MISE_ENV".to_owned(), "ci".to_owned()),
        ]);
        as_the_author(&mut command, &runner);
        let envs: BTreeMap<_, _> = command.get_envs().collect();
        assert_eq!(envs.get(OsStr::new("MISE_ORIGINAL_CWD")), Some(&None));
        assert_eq!(envs.get(OsStr::new("usage_project")), Some(&None));
        assert_eq!(
            envs.get(OsStr::new("MISE_ENV")),
            Some(&Some(OsStr::new("ci")))
        );
    }
}
