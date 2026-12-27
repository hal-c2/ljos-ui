//! The machine cargo's own settings send a build to, where `--target`
//! names none: the bundler has to know it before cargo is run, as what
//! the program draws with and which libraries it links are that
//! machine's.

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
    let home = std::env::var_os("CARGO_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".cargo")));
    named(dir, home.as_deref(), asked, || host(dir)).context(
        "which machine cargo builds for cannot be told from its settings: name it with --target",
    )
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
    // Cargo merges the farthest file first: a nearer one's string wins,
    // and arrays are joined. The variable wins over a string and is joined
    // to an array.
    let mut one = None;
    let mut joined = Vec::new();
    for file in settings_files(dir, home).iter().rev() {
        let mut met = Vec::new();
        for table in expand(file, &mut met)? {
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
fn expand(file: &Path, met: &mut Vec<PathBuf>) -> anyhow::Result<Vec<Table>> {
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
    tables.push(table);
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
