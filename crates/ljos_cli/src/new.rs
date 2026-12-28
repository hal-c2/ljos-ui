//! `ljos new`: a directory with an application that runs, passes its test
//! and builds into a program as it is (docs/research/17-size-tiers.md §6).
//! Its QML and its test are the files beside this one: `new/Main.ljos` and
//! `new/Main.test.ts`, whose window is named after the directory as they
//! are written, and `new/Panel.ljos` and `new/Panel.test.ts` for a screen
//! with no window system.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use clap::Args;
use ljos_compiler::tier::Tier;

use crate::bundle::plan::quote;
use crate::stdout::outln;

const MAIN: &str = include_str!("new/Main.ljos");
const TEST: &str = include_str!("new/Main.test.ts");
const PANEL: &str = include_str!("new/Panel.ljos");
const PANEL_TEST: &str = include_str!("new/Panel.test.ts");
/// The title in [`MAIN`], which the directory's name takes the place of.
const TITLE: &str = "\"counter\"";

#[derive(Args)]
pub struct New {
    /// The directory to make. Its name is the application's. One that is
    /// there already must be empty (`.` is this one).
    dir: PathBuf,
    /// The machine the application is for, by size: `app` is a program
    /// with a window, `panel` one for a Linux screen with no window system.
    /// The others (device, compact, full) cannot be started here yet.
    #[arg(long, value_name = "NAME", default_value = "app", value_parser = crate::tier::parser())]
    tier: Tier,
}

impl New {
    pub fn run(self) -> anyhow::Result<()> {
        if !matches!(self.tier, Tier::App | Tier::Panel) {
            bail!(
                "`ljos new` does not start tier {} yet: it starts app and panel",
                self.tier
            );
        }
        refuse_taken(&self.dir)?;
        let name = name_of(&self.dir)?;
        fs::create_dir_all(&self.dir)
            .with_context(|| format!("cannot make {}", self.dir.display()))?;
        for (file, text) in files(&name, self.tier) {
            let path = self.dir.join(file);
            // Never one that came to be there since the look above.
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut file| file.write_all(text.as_bytes()))
                .with_context(|| format!("cannot write {}", path.display()))?;
            outln!("{}", path.display());
        }
        outln!("");
        if self.dir != Path::new(".") {
            outln!("cd {}", quote(&self.dir.to_string_lossy()));
        }
        outln!("ljos run --watch         # opens it; every save shows at once");
        if self.tier == Tier::Panel {
            outln!("ljos run --tier panel    # shows it as the panel draws it");
        }
        outln!("ljos test                # runs Main.test.ts");
        outln!("ljos bundle              # builds one program in target/bundle/ (needs Rust)");
        Ok(())
    }
}

/// Refuses a `dir` that has something of its author's in it. A repository
/// made before its first file is still empty to them.
fn refuse_taken(dir: &Path) -> anyhow::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("cannot use {}", dir.display())),
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("cannot read {}", dir.display()))?;
        if entry.file_name() != ".git" {
            bail!(
                "{} has files in it ({}): name a new directory",
                dir.display(),
                entry.file_name().to_string_lossy()
            );
        }
    }
    Ok(())
}

/// The last part of `dir`'s path, which `.` and `..` do not name.
fn name_of(dir: &Path) -> anyhow::Result<String> {
    let whole = if dir.exists() {
        dir.canonicalize()
    } else {
        std::path::absolute(dir)
    }
    .with_context(|| format!("cannot tell where {} is", dir.display()))?;
    Ok(whole
        .file_name()
        .map_or_else(|| "app".into(), |name| name.to_string_lossy().into_owned()))
}

/// What a new application named `name` is made of.
fn files(name: &str, tier: Tier) -> [(&'static str, String); 4] {
    let (main, test) = if tier == Tier::Panel {
        (PANEL.to_owned(), PANEL_TEST)
    } else {
        let title = serde_json::Value::from(name).to_string();
        (MAIN.replacen(TITLE, &title, 1), TEST)
    };
    let manifest = format!(
        "\
# What `ljos` reads about the application. `ljos bundle` builds it: there is
# no Rust here for cargo to build.
[package]
name = \"{package}\"
version = \"0.1.0\"
edition = \"2024\"
publish = false

[package.metadata.ljos]
tier = \"{tier}\"
",
        package = package_name(name),
        tier = tier.name(),
    );
    [
        ("Main.ljos", main),
        ("Main.test.ts", test.to_owned()),
        ("Cargo.toml", manifest),
        (".gitignore", "/target\n".to_owned()),
    ]
}

/// `name` as cargo takes a package's: letters, digits, `-` and `_`, and no
/// digit first.
fn package_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let plain = plain.trim_matches('-');
    if plain.is_empty() {
        "app".to_owned()
    } else if plain.starts_with(|c: char| c.is_ascii_digit()) {
        format!("app-{plain}")
    } else {
        plain.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_named_as_cargo_allows() {
        for (name, package) in [
            ("counter", "counter"),
            ("my_app-2", "my_app-2"),
            ("My App", "My-App"),
            ("3d.tool", "app-3d-tool"),
            (".hidden", "hidden"),
            ("ljós", "lj-s"),
            ("日本", "app"),
            ("", "app"),
        ] {
            assert_eq!(package_name(name), package, "{name}");
        }
    }

    #[test]
    fn the_window_is_titled_as_the_directory_is_named() {
        assert_eq!(MAIN.matches(TITLE).count(), 1);
        for (name, title) in [
            ("ljós", "title: \"ljós\"\n"),
            ("a \"b\" \\c", "title: \"a \\\"b\\\" \\\\c\"\n"),
        ] {
            let [(_, main), ..] = files(name, Tier::App);
            assert!(main.contains(title), "{main}");
        }
    }

    #[test]
    fn the_bundle_reads_the_tier_the_application_was_started_for() {
        for tier in [Tier::App, Tier::Panel] {
            let dir = tempfile::tempdir().unwrap();
            for (file, text) in files("a", tier) {
                fs::write(dir.path().join(file), text).unwrap();
            }
            assert_eq!(ljos::build::tier::of_project(dir.path()).unwrap(), tier);
        }
    }

    #[test]
    fn a_directory_with_only_a_repository_in_it_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        refuse_taken(dir.path()).unwrap();
        fs::write(dir.path().join("notes.txt"), "mine").unwrap();
        let refused = refuse_taken(dir.path()).unwrap_err().to_string();
        assert!(refused.contains("has files in it (notes.txt)"), "{refused}");
        assert!(refuse_taken(&dir.path().join("notes.txt")).is_err());
    }
}
