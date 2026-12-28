//! What cargo's own settings say of a build, which the bundler has to
//! know before cargo is run: the machine they send it to where `--target`
//! names none, as what the program draws with and which libraries it links
//! are that machine's; the linker they name for it; and whether they put
//! other values in place of the bundler's own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use toml::{Table, Value};

use super::cargo::{Rust, Settings};

/// Cargo's name for the machine it runs on.
pub const HOST: &str = "host-tuple";

/// The machine cargo builds for when it runs in `dir`, or none where that
/// is this one because nothing names another: `CARGO_BUILD_TARGET`, and
/// `build.target` of the settings files.
pub fn machine(dir: &Path) -> anyhow::Result<Option<String>> {
    let asked = std::env::var("CARGO_BUILD_TARGET")
        .ok()
        .filter(|triple| !triple.is_empty());
    named(dir, home().as_deref(), asked, || host(dir)).context(
        "which machine cargo builds for cannot be told from its settings: name it with --target",
    )
}

/// Refuses settings that put another value in place of one the bundler
/// gives packed-app's build script. The program would be another one than
/// the command says, with an update key nobody named, for one, and nothing
/// would tell. An `[env]` entry without `force` gives way to a variable
/// that is set, as all of these are, so it changes nothing.
pub fn refuse_forced(dir: &Path) -> anyhow::Result<()> {
    if let Some((name, file)) = forced(dir, home().as_deref())? {
        bail!(
            "{} forces {name} (in its [env]), which `ljos bundle` sets from its own flags: take it out of there, and give the flag instead",
            file.display()
        );
    }
    Ok(())
}

fn forced(dir: &Path, home: Option<&Path>) -> anyhow::Result<Option<(String, PathBuf)>> {
    let mut forced = BTreeMap::new();
    for (file, table) in settings(dir, home)? {
        for (name, set) in table
            .get("env")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            if !is_the_bundlers(name) {
                continue;
            }
            match set.get("force").and_then(Value::as_bool) {
                Some(true) => {
                    forced.insert(name.clone(), file.clone());
                }
                Some(false) => {
                    forced.remove(name);
                }
                // The entry is merged into a farther one, whose `force`
                // then holds.
                None => {}
            }
        }
    }
    Ok(forced.pop_first())
}

/// Windows tells variables apart by more than their case alone.
fn is_the_bundlers(name: &str) -> bool {
    const OURS: &str = "LJOS_APP_";
    if cfg!(windows) {
        name.to_ascii_uppercase().starts_with(OURS)
    } else {
        name.starts_with(OURS)
    }
}

/// Who links for a machine, by cargo's settings.
#[derive(Debug, PartialEq, Eq)]
pub enum Linker {
    /// The one they name for that machine.
    Named,
    /// One they name for every machine some `cfg(…)` is true of. Cargo
    /// asks rustc whether it is of this one, and takes one named for the
    /// machine itself before it.
    ByCfg,
    Unnamed,
}

/// The linker cargo run in `dir` has for `triple`.
pub fn linker(dir: &Path, triple: &str) -> anyhow::Result<Linker> {
    linker_of(dir, home().as_deref(), triple)
}

fn linker_of(dir: &Path, home: Option<&Path>, triple: &str) -> anyhow::Result<Linker> {
    let mut linker = Linker::Unnamed;
    for (_, table) in settings(dir, home)? {
        for (machine, set) in table
            .get("target")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            if set.get("linker").is_none() {
                continue;
            }
            if machine == triple {
                return Ok(Linker::Named);
            }
            if machine.starts_with("cfg(") {
                linker = Linker::ByCfg;
            }
        }
    }
    Ok(linker)
}

/// Where cargo keeps what is the user's, settings for every build among it.
fn home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".cargo")))
}

/// The machine rustc is for, as cargo run in `dir` has it.
pub fn host(dir: &Path) -> anyhow::Result<String> {
    Rust {
        tree: None,
        app: dir,
        settings: Settings::default(),
    }
    .host()
}

fn named(
    dir: &Path,
    home: Option<&Path>,
    asked: Option<String>,
    host: impl FnOnce() -> anyhow::Result<String>,
) -> anyhow::Result<Option<String>> {
    // A nearer file's string wins, and arrays are joined. The variable
    // wins over a string and is joined to an array.
    let mut one = None;
    let mut joined = Vec::new();
    for (file, table) in settings(dir, home)? {
        match table.get("build").and_then(|build| build.get("target")) {
            None => {}
            Some(Value::String(triple)) => one = Some(triple.clone()),
            Some(Value::Array(triples)) => joined.extend(
                triples
                    .iter()
                    .filter_map(|triple| triple.as_str().map(str::to_owned)),
            ),
            Some(_) => bail!(
                "{}: build.target is neither a string nor a list of them",
                file.display()
            ),
        }
    }
    let mut machines: Vec<String> = asked.or(one).into_iter().chain(joined).collect();
    if machines.iter().any(|machine| machine == HOST) {
        let host = host()?;
        for machine in &mut machines {
            if machine == HOST {
                machine.clone_from(&host);
            }
        }
    }
    machines.sort();
    machines.dedup();
    if machines.len() > 1 {
        bail!(
            "it is told of more machines than one ({})",
            machines.join(", ")
        );
    }
    Ok(machines.pop())
}

/// The settings of every file cargo reads when it runs in `dir`, in the
/// order it merges them: the farthest first, so that a nearer one's win.
fn settings(dir: &Path, home: Option<&Path>) -> anyhow::Result<Vec<(PathBuf, Table)>> {
    let mut settings = Vec::new();
    for file in settings_files(dir, home).iter().rev() {
        settings.extend(expand(file, &mut Vec::new())?);
    }
    Ok(settings)
}

/// The files cargo reads when it runs in `dir`, the one that binds most
/// first: the directory's, those above it, then cargo's home's.
fn settings_files(dir: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    // Without the extension where both are there.
    let in_dir = |dir: &Path| {
        ["config", "config.toml"]
            .iter()
            .map(|name| dir.join(name))
            .find(|file| file.is_file())
    };
    let mut files: Vec<PathBuf> = dir
        .ancestors()
        .filter_map(|dir| in_dir(&dir.join(".cargo")))
        .collect();
    if let Some(file) = home.and_then(|home| in_dir(&dir.join(home)))
        && !files.contains(&file)
    {
        files.push(file);
    }
    files
}

/// The file's settings after those it includes, in the order they merge.
fn expand(file: &Path, met: &mut Vec<PathBuf>) -> anyhow::Result<Vec<(PathBuf, Table)>> {
    let whole =
        std::fs::canonicalize(file).with_context(|| format!("cannot read {}", file.display()))?;
    if met.contains(&whole) {
        bail!("{} is included again", file.display());
    }
    met.push(whole);
    let text =
        std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let table: Table = text
        .parse()
        .with_context(|| format!("cannot read {}", file.display()))?;
    let mut tables = Vec::new();
    for include in table
        .get("include")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        // A path, or a table with one that may say it need not be there.
        let Some(path) = include
            .as_str()
            .or_else(|| include.get("path").and_then(Value::as_str))
        else {
            continue;
        };
        let path = file.with_file_name(path);
        let optional = include.get("optional").and_then(Value::as_bool);
        if optional == Some(true) && !path.exists() {
            continue;
        }
        tables.extend(expand(&path, met)?);
    }
    tables.push((file.to_owned(), table));
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Place(tempfile::TempDir);

    impl Place {
        fn new(files: &[(&str, &str)]) -> Self {
            let place = Self(tempfile::tempdir().unwrap());
            for (file, text) in files {
                let file = place.0.path().join(file);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            }
            std::fs::create_dir_all(place.0.path().join("above/app")).unwrap();
            place
        }

        /// What cargo run in `above/app` builds for, its home `home`.
        fn machine(&self, asked: Option<&str>) -> anyhow::Result<Option<String>> {
            named(
                &self.0.path().join("above/app"),
                Some(&self.0.path().join("home")),
                asked.map(str::to_owned),
                || Ok("this".into()),
            )
        }

        /// The variable they force, and the file that does.
        fn forced(&self) -> Option<(String, PathBuf)> {
            let (dir, home) = (self.0.path().join("above/app"), self.0.path().join("home"));
            let (name, file) = forced(&dir, Some(&home)).unwrap()?;
            Some((name, file.strip_prefix(self.0.path()).unwrap().to_owned()))
        }

        fn linker(&self, triple: &str) -> Linker {
            let (dir, home) = (self.0.path().join("above/app"), self.0.path().join("home"));
            linker_of(&dir, Some(&home), triple).unwrap()
        }
    }

    const APP: &str = "above/app/.cargo/config.toml";

    #[test]
    fn nothing_named_is_this_machine() {
        let place = Place::new(&[(APP, "[build]\njobs = 2\n")]);
        assert_eq!(place.machine(None).unwrap(), None);
        assert_eq!(place.machine(Some("a")).unwrap().as_deref(), Some("a"));
    }

    #[test]
    fn the_nearest_string_wins_and_the_variable_over_it() {
        let files = [
            ("home/config.toml", "build.target = \"home\""),
            ("above/.cargo/config.toml", "build.target = \"above\""),
            (APP, "build.target = \"app\""),
            // Read before the one with an extension.
            ("above/app/.cargo/config", "build.target = \"host-tuple\""),
        ];
        for (read, triple) in [(1, "home"), (2, "above"), (3, "app"), (4, "this")] {
            let place = Place::new(&files[..read]);
            assert_eq!(place.machine(None).unwrap().as_deref(), Some(triple));
            assert_eq!(place.machine(Some("b")).unwrap().as_deref(), Some("b"));
        }
    }

    #[test]
    fn arrays_are_joined_and_more_machines_than_one_refused() {
        let place = Place::new(&[
            ("above/.cargo/config.toml", "build.target = [\"a\"]"),
            (APP, "build.target = [\"a\"]"),
        ]);
        assert_eq!(place.machine(None).unwrap().as_deref(), Some("a"));
        assert_eq!(place.machine(Some("a")).unwrap().as_deref(), Some("a"));
        let refused = place.machine(Some("b")).unwrap_err().to_string();
        assert!(refused.contains("(a, b)"), "{refused}");
    }

    #[test]
    fn a_variable_of_the_bundlers_is_forced_by_whichever_file_does() {
        const KEY: &str = "LJOS_APP_UPDATE_KEY";
        let env = |set: &str| format!("[env]\n{KEY} = {set}\n");
        let forces = env("{ value = \"k\", force = true }");
        for file in [
            "home/config.toml",
            "above/.cargo/config.toml",
            APP,
            "above/app/.cargo/one.toml",
        ] {
            let mut files = vec![(file, forces.as_str())];
            if file.ends_with("one.toml") {
                files.push((APP, "include = [\"one.toml\"]"));
            }
            assert_eq!(
                Place::new(&files).forced(),
                Some((KEY.to_owned(), file.into()))
            );
        }

        // Cargo leaves a variable that is set as it is.
        for text in [
            env("\"k\""),
            env("{ value = \"k\" }"),
            env("{ value = \"k\", force = false }"),
            "[env]\nMINE = { value = \"k\", force = true }\n".to_owned(),
        ] {
            assert_eq!(Place::new(&[(APP, text.as_str())]).forced(), None, "{text}");
        }

        // Tables of the same name are merged, key by key.
        let far = ("home/config.toml", forces.as_str());
        let near = env("{ value = \"n\" }");
        assert!(Place::new(&[far, (APP, near.as_str())]).forced().is_some());
        let near = env("{ value = \"n\", force = false }");
        assert_eq!(Place::new(&[far, (APP, near.as_str())]).forced(), None);
    }

    #[test]
    fn a_linker_is_named_for_a_machine_or_by_what_is_true_of_it() {
        let place = Place::new(&[
            ("home/config.toml", "[target.a]\nlinker = \"a-cc\"\n"),
            (APP, "[target.b]\nrunner = \"b-run\"\n"),
        ]);
        assert_eq!(place.linker("a"), Linker::Named);
        assert_eq!(place.linker("b"), Linker::Unnamed);

        let place = Place::new(&[
            ("home/config.toml", "[target.a]\nlinker = \"a-cc\"\n"),
            (APP, "[target.'cfg(unix)']\nlinker = \"cc\"\n"),
        ]);
        assert_eq!(place.linker("a"), Linker::Named);
        assert_eq!(place.linker("b"), Linker::ByCfg);
    }

    #[test]
    fn a_file_is_read_after_what_it_includes() {
        let place = Place::new(&[
            (
                APP,
                "include = [\"one.toml\", { path = \"gone.toml\", optional = true }]\n",
            ),
            ("above/app/.cargo/one.toml", "build.target = \"one\""),
        ]);
        assert_eq!(place.machine(None).unwrap().as_deref(), Some("one"));

        let place = Place::new(&[
            (
                APP,
                "include = [{ path = \"one.toml\" }]\nbuild.target = \"app\"",
            ),
            ("above/app/.cargo/one.toml", "build.target = \"one\""),
        ]);
        assert_eq!(place.machine(None).unwrap().as_deref(), Some("app"));

        for text in ["include = [\"config.toml\"]", "include = [\"gone.toml\"]"] {
            let refused = Place::new(&[(APP, text)]).machine(None).unwrap_err();
            assert!(refused.to_string().contains(".toml"), "{refused}");
        }
    }
}
