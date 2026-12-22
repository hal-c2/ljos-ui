//! A program the author builds with the bundle in a scenario
//! (`When the author runs "mise-tasks/bundle . --out app"`): a build of
//! the scenario's own files, which a runner with no Rust cannot make. As
//! with a set's programs ([`super::set`]), a run that builds them keeps
//! what each build wrote into the project under `LJOS_DYLIB_PROGRAMS_OUT`,
//! and a runner with no Rust copies it from `LJOS_DYLIB_PROGRAMS` in place
//! of the build, named by the command and the project it ran on.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::set::{KEPT_BY, PROGRAMS_OUT_VAR, PROGRAMS_VAR, copy_runnable, files_below, key};

/// Where under [`PROGRAMS_VAR`] the bundle's own programs are, apart from
/// the sets', whose directories are named by their flags.
const BUNDLED: &str = "bundled";
/// What the build wrote into the project, by its path there.
const FILES: &str = "files";
/// What the build printed, its errors first, as the step keeps it.
const OUTPUT: &str = "output";
/// What the build printed on its output alone.
const STDOUT: &str = "stdout";
/// What the build exited with.
const STATUS: &str = "status";

/// Whether `line` runs the bundle to build a program: neither a dry run,
/// which builds nothing, nor an update, which `ljos` makes.
#[must_use]
pub fn builds_a_program(line: &str) -> bool {
    let mut words = line.split_whitespace();
    words.next() == Some("mise-tasks/bundle")
        && !words.any(|word| {
            word == "--dry" || word == "--update-for" || word.starts_with("--update-for=")
        })
}

/// What the build printed, as the step keeps it.
#[derive(Debug)]
pub struct Said {
    /// What it exited with: a build that fails is kept too, for the
    /// scenario that says it does.
    pub status: i32,
    pub output: String,
    pub stdout: String,
}

/// A name for the build `line` makes, run in `within` (the project's own
/// directory when `None`) with the author's `env`, of the files under
/// `project` as they are before it runs: what the run that keeps the
/// program and the one that copies it share.
///
/// # Errors
/// A file of the project cannot be read.
pub fn name(
    line: &str,
    within: Option<&str>,
    env: &BTreeMap<String, Option<String>>,
    project: &Path,
) -> Result<String, String> {
    let mut parts: Vec<Vec<u8>> = vec![
        line.as_bytes().to_vec(),
        within.unwrap_or_default().as_bytes().to_vec(),
    ];
    for (variable, value) in env {
        parts.push(variable.as_bytes().to_vec());
        // Set to nothing and taken away are two environments.
        parts.push(
            value
                .as_ref()
                .map_or_else(|| b"\0unset".to_vec(), |value| value.as_bytes().to_vec()),
        );
    }
    let mut files = Vec::new();
    files_below(project, "", &mut files)?;
    for file in files {
        let bytes =
            fs::read(project.join(&file)).map_err(|e| format!("cannot read {file}: {e}"))?;
        parts.push(file.into_bytes());
        parts.push(bytes);
    }
    Ok(key(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>()))
}

/// The programs [`PROGRAMS_VAR`] names, built already: a runner with no
/// Rust copies each build from there.
#[must_use]
pub fn programs() -> Option<PathBuf> {
    std::env::var_os(PROGRAMS_VAR).map(PathBuf::from)
}

/// Where [`PROGRAMS_OUT_VAR`] says a run that builds keeps each build.
#[must_use]
pub fn programs_out() -> Option<PathBuf> {
    std::env::var_os(PROGRAMS_OUT_VAR).map(PathBuf::from)
}

/// The build named `name` as the run that kept it under `programs` left
/// it: what it wrote, copied into `project`, and what it printed.
///
/// # Errors
/// This build is not among the `programs`, or a file cannot be copied.
pub fn copied(programs: &Path, line: &str, name: &str, project: &Path) -> Result<Said, String> {
    let kept = programs.join(BUNDLED).join(name);
    if !kept.join(OUTPUT).is_file() {
        return Err(format!(
            "{PROGRAMS_VAR} has no program `{line}` built from these files ({}); the run that \
             builds them sets {PROGRAMS_OUT_VAR} and runs this scenario; {KEPT_BY}",
            kept.display()
        ));
    }
    let mut files = Vec::new();
    // A build that fails may write no file, and an artifact has no empty
    // directories: a runner that downloads that build has none for its files.
    if kept.join(FILES).is_dir() {
        files_below(&kept.join(FILES), "", &mut files)?;
    }
    for file in files {
        let to = project.join(&file);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        }
        // An artifact a runner downloads has lost its files' modes, and a
        // program the bundle wrote is run.
        copy_runnable(&kept.join(FILES).join(&file), &to)?;
    }
    let read = |what: &str| {
        fs::read_to_string(kept.join(what))
            .map_err(|e| format!("cannot read {}: {e}", kept.join(what).display()))
    };
    let status = read(STATUS)?;
    Ok(Said {
        status: status
            .parse()
            .map_err(|e| format!("{} says {status:?}: {e}", kept.join(STATUS).display()))?,
        output: read(OUTPUT)?,
        stdout: read(STDOUT)?,
    })
}

/// Each file under `project`, with its length and when it was written:
/// what tells the files a build wrote from those it found.
pub type Files = BTreeMap<String, (u64, Option<SystemTime>)>;

/// The files under `project` now.
///
/// # Errors
/// The directory or a file's metadata cannot be read.
pub fn files(project: &Path) -> Result<Files, String> {
    let mut names = Vec::new();
    files_below(project, "", &mut names)?;
    names
        .into_iter()
        .map(|file| {
            let meta = fs::metadata(project.join(&file))
                .map_err(|e| format!("cannot read {file}: {e}"))?;
            Ok((file, (meta.len(), meta.modified().ok())))
        })
        .collect()
}

/// Keeps under `out` what the build named `name` wrote into `project`
/// (each file that is not in `before`, or has changed since) and what it
/// `said`, for a runner with no Rust to copy.
///
/// # Errors
/// A file cannot be copied or written.
pub fn keep(
    out: &Path,
    name: &str,
    project: &Path,
    before: &Files,
    said: &Said,
) -> Result<(), String> {
    let kept = out.join(BUNDLED).join(name);
    fs::create_dir_all(kept.join(FILES))
        .map_err(|e| format!("cannot make {}: {e}", kept.display()))?;
    for (file, now) in files(project)? {
        if before.get(&file) == Some(&now) {
            continue;
        }
        let to = kept.join(FILES).join(&file);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        }
        copy_runnable(&project.join(&file), &to)?;
    }
    let write = |what: &str, text: &str| {
        fs::write(kept.join(what), text)
            .map_err(|e| format!("cannot write {}: {e}", kept.join(what).display()))
    };
    write(STATUS, &said.status.to_string())?;
    write(STDOUT, &said.stdout)?;
    // Last: the one a copy looks for, so a keep cut short is no program.
    write(OUTPUT, &said.output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_is_a_bundle_neither_dry_nor_an_update() {
        assert!(builds_a_program("mise-tasks/bundle . --out app"));
        assert!(builds_a_program("mise-tasks/bundle --dylib --out set"));
        assert!(!builds_a_program("mise-tasks/bundle . --dry"));
        assert!(!builds_a_program(
            "mise-tasks/bundle shapes --update-for app.kept.json --dry"
        ));
        assert!(!builds_a_program(
            "mise-tasks/bundle second --update-for app"
        ));
        assert!(!builds_a_program(
            "mise-tasks/bundle second --update-for=app"
        ));
        assert!(!builds_a_program("ljos update second --for app"));
        assert!(!builds_a_program("mise-tasks/features:run"));
    }

    #[test]
    fn the_name_changes_with_the_command_the_files_and_the_environment() {
        let project = tempfile::tempdir().unwrap();
        fs::write(project.path().join("Main.qml"), "Item {}").unwrap();
        let env = BTreeMap::new();
        let line = "mise-tasks/bundle . --out app";
        let first = name(line, None, &env, project.path()).unwrap();
        assert_eq!(first, name(line, None, &env, project.path()).unwrap());
        assert_ne!(
            first,
            name(
                "mise-tasks/bundle . --out other",
                None,
                &env,
                project.path()
            )
            .unwrap()
        );
        assert_ne!(
            first,
            name(line, Some("sub"), &env, project.path()).unwrap()
        );
        let mut unset = BTreeMap::new();
        unset.insert("X".to_owned(), None);
        let mut empty = BTreeMap::new();
        empty.insert("X".to_owned(), Some(String::new()));
        assert_ne!(
            name(line, None, &unset, project.path()).unwrap(),
            name(line, None, &empty, project.path()).unwrap()
        );
        fs::write(project.path().join("Main.qml"), "Item { }").unwrap();
        assert_ne!(first, name(line, None, &env, project.path()).unwrap());
    }

    #[test]
    fn a_kept_build_is_copied_with_what_it_wrote_and_said_and_nothing_it_found() {
        let built = tempfile::tempdir().unwrap();
        fs::write(built.path().join("Main.qml"), "Item {}").unwrap();
        let before = files(built.path()).unwrap();
        fs::write(built.path().join("app"), "the program").unwrap();
        fs::create_dir(built.path().join("app.size")).unwrap();
        fs::write(built.path().join("app.size/app.size.json"), "{}").unwrap();
        let said = Said {
            status: 3,
            output: "errors\nbuilt".to_owned(),
            stdout: "built".to_owned(),
        };
        let programs = tempfile::tempdir().unwrap();
        keep(programs.path(), "n", built.path(), &before, &said).unwrap();

        let shard = tempfile::tempdir().unwrap();
        fs::write(shard.path().join("Main.qml"), "Item {}").unwrap();
        let copy = copied(programs.path(), "mise-tasks/bundle", "n", shard.path()).unwrap();
        assert_eq!(
            (copy.status, copy.output.as_str(), copy.stdout.as_str()),
            (3, "errors\nbuilt", "built")
        );
        assert_eq!(
            fs::read_to_string(shard.path().join("app")).unwrap(),
            "the program"
        );
        assert_eq!(
            fs::read_to_string(shard.path().join("app.size/app.size.json")).unwrap(),
            "{}"
        );
        let mut kept = Vec::new();
        files_below(
            &programs.path().join(BUNDLED).join("n").join(FILES),
            "",
            &mut kept,
        )
        .unwrap();
        assert_eq!(kept, ["app", "app.size/app.size.json"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(shard.path().join("app"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111, "the program copied is runnable");
        }
    }

    // The artifact a shard downloads has only files: the directory of a
    // build that wrote none is not in it.
    #[test]
    fn a_build_that_failed_and_wrote_nothing_is_copied_from_an_artifact() {
        let project = tempfile::tempdir().unwrap();
        fs::write(project.path().join("Main.qml"), "Item {}").unwrap();
        let before = files(project.path()).unwrap();
        let said = Said {
            status: 1,
            output: "refused".to_owned(),
            stdout: String::new(),
        };
        let programs = tempfile::tempdir().unwrap();
        keep(programs.path(), "n", project.path(), &before, &said).unwrap();
        fs::remove_dir(programs.path().join(BUNDLED).join("n").join(FILES)).unwrap();

        let copy = copied(programs.path(), "mise-tasks/bundle", "n", project.path()).unwrap();
        assert_eq!(
            (copy.status, copy.output.as_str(), copy.stdout.as_str()),
            (1, "refused", "")
        );
        assert_eq!(files(project.path()).unwrap(), before);
    }

    #[test]
    fn a_build_no_run_kept_says_how_to_keep_it() {
        let programs = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let err = copied(
            programs.path(),
            "mise-tasks/bundle . --out app",
            "n",
            project.path(),
        )
        .unwrap_err();
        assert!(err.contains("mise-tasks/bundle . --out app"), "{err}");
        assert!(err.contains(PROGRAMS_OUT_VAR), "{err}");
        for said in [
            "`features-build`",
            "scripts/ci-features-build.sh",
            "scripts/set-steps.txt",
        ] {
            assert!(err.contains(said), "{said}: {err}");
        }
    }
}
