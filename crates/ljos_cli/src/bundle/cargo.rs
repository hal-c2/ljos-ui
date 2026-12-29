//! Running cargo and rustc: where, with which variables, and what they
//! built.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};

use super::chromium::Chromium;
use super::toolkit::Tree;
use super::{kept, plan};

/// What this run changes of its environment for the programs it starts.
#[derive(Debug, Default)]
pub struct Settings(BTreeMap<String, Option<OsString>>);

impl Settings {
    /// What the programs started see; a variable set to nothing counts as
    /// not set.
    pub fn get(&self, name: &str) -> Option<OsString> {
        self.0
            .get(name)
            .cloned()
            .unwrap_or_else(|| std::env::var_os(name))
            .filter(|value| !value.is_empty())
    }

    pub fn set(&mut self, name: impl Into<String>, value: impl Into<OsString>) {
        self.0.insert(name.into(), Some(value.into()));
    }

    pub fn unset(&mut self, name: impl Into<String>) {
        self.0.insert(name.into(), None);
    }

    fn apply(&self, command: &mut Command) {
        for (name, value) in &self.0 {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
}

fn tool(variable: &str, name: &str) -> Command {
    Command::new(
        std::env::var_os(variable)
            .filter(|program| !program.is_empty())
            .unwrap_or_else(|| name.into()),
    )
}

/// Cargo: the one `CARGO` names, or the one on `PATH`.
pub fn program() -> Command {
    tool("CARGO", "cargo")
}

fn started(command: &mut Command) -> anyhow::Result<std::process::Child> {
    let program = command.get_program().to_string_lossy().into_owned();
    command.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            anyhow::anyhow!(
                "a program is built with Rust, and there is no {program} here: install Rust {} or newer from https://rustup.rs",
                env!("CARGO_PKG_RUST_VERSION")
            )
        } else {
            anyhow::anyhow!("cannot start {program}: {e}")
        }
    })
}

/// What `command` prints; what it says of its work goes to the terminal.
pub fn read(command: &mut Command) -> anyhow::Result<String> {
    let output = started(command.stdin(Stdio::null()).stdout(Stdio::piped()))?
        .wait_with_output()
        .context("cannot read what it prints")?;
    if !output.status.success() {
        bail!(
            "{} failed ({})",
            command.get_program().to_string_lossy(),
            output.status
        );
    }
    String::from_utf8(output.stdout).context("it prints no text")
}

/// The machine Rust builds for when none is named.
fn host_of(version: &str) -> Option<String> {
    version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(str::to_owned)
}

/// Rust, run for one application against one toolkit.
#[derive(Debug)]
pub struct Rust<'a> {
    /// None in a dry run, for a toolkit that is not fetched yet.
    pub tree: Option<&'a Tree>,
    pub app: &'a Path,
    pub settings: Settings,
}

/// A program cargo built.
#[derive(Debug, PartialEq, Eq)]
pub struct Built {
    pub program: PathBuf,
    /// The machine named to cargo, by `--target`, `CARGO_BUILD_TARGET` or
    /// its settings; none for this one.
    pub triple: Option<String>,
    pub chromium: Chromium,
}

impl Rust<'_> {
    /// Where cargo and rustc run, whose settings are then the ones that
    /// count.
    pub fn dir(&self) -> &Path {
        match self.tree {
            Some(tree) if !tree.cached => &tree.root,
            _ => self.app,
        }
    }

    fn placed(&self, mut command: Command) -> Command {
        command.current_dir(self.dir());
        self.settings.apply(&mut command);
        command
    }

    pub fn rustc(&self) -> Command {
        self.placed(tool("RUSTC", "rustc"))
    }

    pub fn host(&self) -> anyhow::Result<String> {
        let version = read(self.rustc().arg("-vV"))?;
        host_of(&version).context("rustc -vV does not say which machine this is")
    }

    /// `words` with what cargo needs besides in this place: a tree cargo
    /// keeps is not the directory it runs in, and its lock file is not
    /// ours to change.
    pub fn words(&self, words: &[String]) -> Vec<String> {
        words_for(self.tree, words)
    }

    /// Where cargo keeps what it builds, so that a second bundle builds
    /// only what changed.
    pub fn build_dir(&self) -> anyhow::Result<PathBuf> {
        let tree = self.tree.context("no toolkit to build with")?;
        let manifest = tree.root.join("Cargo.toml");
        let mut command = self.placed(program());
        command
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .args(["--offline", "--manifest-path"])
            .arg(manifest);
        let metadata: serde_json::Value =
            serde_json::from_str(&read(&mut command)?).context("cargo metadata printed no JSON")?;
        let dir = metadata["build_directory"]
            .as_str()
            .or_else(|| metadata["target_directory"].as_str())
            .context("cargo metadata names no build directory")?;
        Ok(kept_in(tree, dir.into(), || {
            kept::place().unwrap_or_else(|| self.app.join("target").join("ljos"))
        }))
    }

    /// Builds the program. Every application builds to the same
    /// `packed-app`, so two runs at once would race for it: each run takes
    /// it from `into`, a directory of its own, while what they are built
    /// from stays in the one build directory.
    pub fn build(
        &self,
        words: &[String],
        app: &[(&str, OsString)],
        build_dir: &Path,
        into: &Path,
    ) -> anyhow::Result<Built> {
        let mut command = self.placed(program());
        command
            .args(self.words(words))
            .arg("--message-format=json-render-diagnostics")
            .arg("--target-dir")
            .arg(into)
            .env("CARGO_BUILD_BUILD_DIR", build_dir)
            .envs(app.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = started(&mut command)?;
        let mut program = None;
        let mut chromium = Chromium::default();
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines() {
                let line = line.context("cannot read what cargo prints")?;
                match serde_json::from_str::<serde_json::Value>(&line) {
                    Ok(message) => {
                        chromium.take(&message);
                        program = program_of(&message).or(program);
                    }
                    Err(_) => crate::stderr::line(&line),
                }
            }
        }
        let status = child.wait().context("cannot wait for cargo")?;
        if !status.success() {
            bail!("cargo failed ({status})");
        }
        let program = program.context("cargo built no program")?;
        let triple = triple_of(&program, into);
        Ok(Built {
            program,
            triple,
            chromium,
        })
    }
}

/// Where the build is kept, for a `tree` whose own cargo would keep it in
/// `dir`: below `kept`, unless cargo's settings name a place. `kept` makes
/// its directory, so it is called only for a build that goes there.
fn kept_in(tree: &Tree, dir: PathBuf, kept: impl FnOnce() -> PathBuf) -> PathBuf {
    if !tree.cached {
        return dir;
    }
    // With nothing set, cargo builds in the tree it keeps, which nobody
    // cleans.
    let kept = if dir.starts_with(&tree.root) {
        kept()
    } else {
        dir.join("ljos")
    };
    // Each revision has a directory of its own. Cargo names a workspace's
    // crates alike in every revision, and never looks at the age of a file
    // in its own cache: it would link what another revision left.
    let revision = tree.root.file_name().unwrap_or_default();
    kept.join(revision)
}

fn words_for(tree: Option<&Tree>, words: &[String]) -> Vec<String> {
    let mut words = words.to_vec();
    if let Some(tree) = tree.filter(|tree| tree.cached) {
        let manifest = tree.root.join("Cargo.toml");
        words.splice(
            1..1,
            [
                "--manifest-path".to_owned(),
                manifest.to_string_lossy().into_owned(),
                "--locked".to_owned(),
            ],
        );
    }
    words
}

/// The program, where `message` is cargo saying it has built it.
fn program_of(message: &serde_json::Value) -> Option<PathBuf> {
    let name = message["target"]["name"].as_str();
    (message["reason"] == "compiler-artifact" && name.is_some_and(plan::is_program))
        .then(|| message["executable"].as_str().map(PathBuf::from))
        .flatten()
}

/// Cargo builds for this machine into `<profile>/`, and for one that was
/// named into `<triple>/<profile>/`.
fn triple_of(program: &Path, into: &Path) -> Option<String> {
    let whole = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let (program, into) = (whole(program), whole(into));
    let below = program.strip_prefix(into).ok()?;
    let parts: Vec<&OsStr> = below.iter().collect();
    match parts.as_slice() {
        [triple, _profile, _file] => Some(triple.to_string_lossy().into_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_which_machine_it_is_for() {
        let into = Path::new("/w/.run.x");
        for (program, triple) in [
            ("/w/.run.x/small/packed-app", None),
            ("/w/.run.x/a-b-c/small/packed-app", Some("a-b-c")),
            ("/elsewhere/a/b/packed-app", None),
        ] {
            assert_eq!(triple_of(Path::new(program), into).as_deref(), triple);
        }
    }

    #[test]
    fn only_the_programs_own_artifact_is_it() {
        let message = |name: &str, executable: serde_json::Value| {
            serde_json::json!({
                "reason": "compiler-artifact",
                "target": { "name": name },
                "executable": executable,
            })
        };
        for name in ["packed-app", "packed-panel"] {
            assert_eq!(program_of(&message(name, "/p".into())), Some("/p".into()));
        }
        assert_eq!(program_of(&message("build-script", "/p".into())), None);
        assert_eq!(
            program_of(&message("packed-app", serde_json::Value::Null)),
            None
        );
    }

    #[test]
    fn a_kept_tree_is_named_and_its_lock_file_left_alone() {
        let words = ["build".to_owned(), "-p".to_owned(), "x".to_owned()];
        let tree = |cached| Tree {
            root: "/c".into(),
            cached,
        };
        assert_eq!(words_for(None, &words), words);
        assert_eq!(words_for(Some(&tree(false)), &words), words);
        let manifest = Path::new("/c").join("Cargo.toml");
        assert_eq!(
            words_for(Some(&tree(true)), &words).join(" "),
            format!("build --manifest-path {} --locked -p x", manifest.display())
        );
    }

    #[test]
    fn a_kept_tree_is_built_in_a_directory_of_its_revision() {
        let tree = |root: &str, cached| Tree {
            root: root.into(),
            cached,
        };
        let kept = || PathBuf::from("/kept");
        for (tree, dir, place) in [
            (tree("/c/1a", true), "/c/1a/target", "/kept/1a"),
            (tree("/c/2b", true), "/c/2b/target", "/kept/2b"),
        ] {
            assert_eq!(kept_in(&tree, dir.into(), kept), Path::new(place));
        }
        let unused = || -> PathBuf { panic!("cargo's settings name the place") };
        for (tree, dir, place) in [
            (tree("/c/1a", true), "/shared", "/shared/ljos/1a"),
            (tree("/src", false), "/src/target", "/src/target"),
        ] {
            assert_eq!(kept_in(&tree, dir.into(), unused), Path::new(place));
        }
    }

    #[test]
    fn rustc_names_the_host() {
        assert_eq!(
            host_of("rustc 1.98.1\nbinary: rustc\nhost: a-b-c\n").as_deref(),
            Some("a-b-c")
        );
        assert_eq!(host_of("rustc 1.98.1\n"), None);
    }
}
