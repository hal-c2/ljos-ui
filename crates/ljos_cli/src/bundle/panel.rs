//! `ljos bundle --tier panel`: a program for a Linux screen with no window
//! system, built from `examples/packed-panel` (docs/research/17-size-tiers.md
//! §2.1). It is the program a microcontroller runs, so it has no window, no
//! JS engine, no compiler and no module to load, and what `ljos bundle`
//! asks of those for the `app` tier is refused by name.

use std::ffi::OsString;
use std::path::Path;

use anyhow::{Context as _, bail};
use ljos::build::Device;
use ljos_compiler::tier::Tier;

use super::cargo::{self, Rust, Settings};
use super::plan::{self, quote};
use super::toolkit::Tree;
use super::{
    Bundle, beside, files_key, machine, make_parent, name_trial, report, run_directory, size_of,
    take_turn,
};
use crate::stdout::outln;

/// What a program of this tier is without, said where one is made.
const WITHOUT: &str = "it publishes no accessibility tree, so no screen reader reads it; a panic aborts it (SIGABRT), and its service manager starts it again";

/// A panel's program, as the command line makes it.
pub struct Program<'a> {
    asked: &'a Bundle,
    app: &'a Path,
    /// The application's name: its directory's.
    name: &'a str,
    profile: &'a str,
    out: &'a Path,
    /// Where the bundler keeps what it makes on the way.
    work: &'a Path,
    /// The machine named by `--target`, `CARGO_BUILD_TARGET` or cargo's
    /// settings.
    built_for: Option<&'a str>,
}

/// Refuses, by name, what the command line asks of a program with a window.
pub fn refuse(asked: &Bundle) -> anyhow::Result<()> {
    let given = [
        ("--title", asked.title.is_some()),
        ("--3d", asked.three_d),
        ("--no-gpu", asked.no_gpu),
        ("--no-x11", asked.no_x11),
        ("--no-title-bar", asked.no_title_bar),
        ("--no-js", asked.no_js),
        ("--js", asked.js),
        ("--inspector", asked.inspector),
        ("--with", !asked.with.is_empty()),
        ("--shake", asked.shake != "types"),
        ("--keep", !asked.keep.is_empty()),
        ("--keep-style", !asked.keep_style.is_empty()),
        ("--list-styles", asked.list_styles),
        ("--list-files", asked.list_files),
        ("--list-code", asked.list_code),
        ("--list-parts", asked.list_parts),
        ("--locale", !asked.locale.is_empty()),
        ("--subset-font", !asked.subset_font.is_empty()),
        ("--strip-docs", asked.strip_docs),
        ("--keep-docs", asked.keep_docs),
        ("--dylib", asked.dylib),
        ("--update-for", asked.update_for.is_some()),
        ("--update-key", asked.update_key.is_some()),
        ("--sign", asked.sign.is_some()),
    ];
    let given: Vec<&str> = given
        .into_iter()
        .filter_map(|(name, given)| given.then_some(name))
        .collect();
    if !given.is_empty() {
        bail!(
            "{} {} for a program of tier app: one of tier panel has no window, no JS engine and no modules, and carries only what its files reach",
            given.join(", "),
            if given.len() == 1 { "is" } else { "are" }
        );
    }
    Ok(())
}

/// Refuses a machine whose screens and input devices are not Linux's.
pub fn check_machine(machine: &str) -> anyhow::Result<()> {
    if machine != "linux" && !machine.contains("-linux-") || machine.contains("android") {
        bail!(
            "a program of tier panel runs on Linux, on its DRM or framebuffer screens, not on {machine}: name a Linux machine with --target"
        );
    }
    Ok(())
}

impl<'a> Program<'a> {
    /// Holds the application to the tier, as the build will, and says what
    /// it found: an error is said here, before cargo builds a toolkit.
    pub fn of(
        asked: &'a Bundle,
        app: &'a Path,
        name: &'a str,
        work: &'a Path,
        out: &'a Path,
        built_for: Option<&'a str>,
    ) -> anyhow::Result<Self> {
        let files = Device::of_package(app)
            .with_root(&asked.root)
            .plan(&[app], Tier::Panel)?;
        for d in &files.diagnostics {
            outln!("{d}");
        }
        for warning in &files.warnings {
            outln!("warning: {warning}");
        }
        let count = files.main.len() + files.design.len();
        outln!(
            "carries {count} file{} and the glyphs they draw",
            if count == 1 { "" } else { "s" }
        );
        Ok(Self {
            asked,
            app,
            name,
            profile: asked.profile.as_deref().unwrap_or("small"),
            out,
            work,
            built_for,
        })
    }

    fn words(&self) -> Vec<String> {
        plan::panel_words(self.profile, self.asked.target.as_deref())
    }

    /// The variables packed-panel's build script reads.
    fn variables(&self) -> Vec<(&'static str, OsString)> {
        vec![
            ("LJOS_APP_DIR", self.app.as_os_str().to_owned()),
            ("LJOS_APP_ROOT", self.asked.root.clone().into()),
        ]
    }

    /// The profile's settings: a panic aborts, so the program is without
    /// its unwinding tables, and a report reads the symbols, and strips the
    /// program itself.
    fn profile_settings(&self) -> Vec<(String, &'static str)> {
        let mut settings = vec![(plan::profile_variable(self.profile, "PANIC"), "abort")];
        if self.asked.report {
            settings.push((plan::profile_variable(self.profile, "STRIP"), "false"));
        }
        settings
    }

    fn rust<'t>(&self, tree: Option<&'t Tree>) -> Rust<'t>
    where
        'a: 't,
    {
        let mut settings = Settings::default();
        for (name, value) in self.profile_settings() {
            settings.set(name, value);
        }
        Rust {
            tree,
            app: self.app,
            settings,
        }
    }

    /// `--dry`: what would be built, as a shell would take it.
    pub fn say(&self, tree: Option<&Tree>) {
        let rust = self.rust(tree);
        outln!("cd {}", quote(&rust.dir().to_string_lossy()));
        let mut line = String::new();
        for (name, value) in self.profile_settings() {
            line += &format!("{name}={value} ");
        }
        for (name, value) in self.variables() {
            line += &format!("{name}={} ", quote(&value.to_string_lossy()));
        }
        line += &format!(
            "cargo {} --message-format=json-render-diagnostics",
            plan::line(&rust.words(&self.words()))
        );
        outln!("{line}");
        if line.contains("$'") {
            outln!("(that line is for bash: a plain sh does not read its $'…')");
        }
        let out = self.out.display();
        outln!("into {out}: {WITHOUT}");
        if self.asked.report {
            outln!(
                "would report into {out}.size.json: the stripped size, the size under gzip -9, the sections and the symbols by crate and by family"
            );
        }
    }

    pub fn build(&self, tree: &Tree) -> anyhow::Result<()> {
        let mut rust = self.rust(Some(tree));
        let host = rust.host()?;
        if let Some(triple) = self.built_for.filter(|triple| *triple != host) {
            machine::name_pkg_config(&mut rust.settings, triple);
        }
        if let Some(triple) = &self.asked.target {
            machine::prepare(&mut rust, triple, &host, self.work)?;
        }
        let mut variables = self.variables();
        variables.push(("LJOS_APP_FILES", files_key(self.app)?.into()));
        let run = run_directory(self.work)?;
        let build_dir = rust.build_dir()?;
        let _turn = tree.cached.then(|| take_turn(&build_dir)).transpose()?;
        name_trial(self.profile, self.asked.report);
        let built = rust.build(&self.words(), &variables, &build_dir, run.path())?;
        make_parent(self.out)?;

        let made_for = built.triple.as_deref().unwrap_or(&host);
        if self.asked.report {
            let weigher = report::Weigher {
                toolkit: &tree.root,
                profile: self.profile,
                triple: made_for,
                cross: made_for != host,
                rustc: cargo::read(rust.rustc().arg("--version"))?
                    .trim()
                    .to_owned(),
            };
            weigher.weigh(
                &built.program,
                self.out,
                &beside(self.out, ".size.json"),
                self.name,
            )?;
        } else {
            std::fs::copy(&built.program, self.out)
                .with_context(|| format!("cannot write {}", self.out.display()))?;
        }
        outln!(
            "{}: {} bytes ({} profile, {made_for}, without the JS engine)",
            self.out.display(),
            size_of(self.out)?,
            self.profile
        );
        outln!("{WITHOUT}");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[derive(clap::Parser)]
    struct Line {
        #[command(flatten)]
        bundle: Bundle,
    }

    fn refused(words: &[&str]) -> Option<String> {
        let words = ["bundle"].iter().chain(words);
        let line = Line::try_parse_from(words).unwrap_or_else(|e| panic!("{e}"));
        refuse(&line.bundle).err().map(|e| e.to_string())
    }

    #[test]
    fn an_option_for_a_window_is_refused_by_its_name() {
        let kept = [
            "app",
            "--tier=panel",
            "--root=Face",
            "--target=aarch64-unknown-linux-musl",
            "--profile=release",
            "--out=face",
            "--report",
            "--toolkit=/t",
            "--dry",
        ];
        assert_eq!(refused(&kept), None);
        let said = refused(&["--no-gpu", "--with=woff"]).unwrap();
        assert!(said.starts_with("--no-gpu, --with are for"), "{said}");
    }

    /// An option added for the `app` tier is refused here or, if a panel's
    /// program has it, named here as kept.
    #[test]
    fn every_option_is_kept_or_refused() {
        use clap::CommandFactory as _;
        const KEPT: &[&str] = &[
            "dir", "root", "tier", "target", "profile", "out", "report", "toolkit", "dry",
        ];
        for arg in Line::command().get_arguments() {
            let Some(long) = arg.get_long() else { continue };
            if KEPT.contains(&arg.get_id().as_str()) {
                continue;
            }
            let word = if arg.get_action().takes_values() {
                format!("--{long}=modules")
            } else {
                format!("--{long}")
            };
            let said = refused(&[&word]).unwrap_or_else(|| panic!("{word} is not refused"));
            assert!(said.starts_with(&format!("--{long} is for")), "{said}");
        }
    }

    #[test]
    fn a_panel_is_a_linux_machines() {
        for machine in ["linux", "aarch64-unknown-linux-musl"] {
            check_machine(machine).unwrap();
        }
        for machine in ["macos", "aarch64-linux-android", "x86_64-pc-windows-msvc"] {
            assert!(check_machine(machine).is_err(), "{machine}");
        }
    }
}
