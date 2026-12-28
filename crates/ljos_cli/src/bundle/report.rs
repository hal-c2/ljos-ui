//! What a program weighs and where: `scripts/size_report.py` of the
//! toolkit the program is built with, which strips it as it reads it.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, bail};

/// What a report says of the build besides its size.
#[derive(Debug)]
pub struct Weigher<'a> {
    pub toolkit: &'a Path,
    pub profile: &'a str,
    pub triple: &'a str,
    /// Whether that is another machine, whose tools read its programs.
    pub cross: bool,
    pub rustc: String,
}

impl Weigher<'_> {
    fn script(&self) -> Command {
        let mut python = Command::new("python3");
        python
            .arg("-I")
            .arg(self.toolkit.join("scripts/size_report.py"));
        python
    }

    /// Strips `built` into `stripped` and writes what it weighs to `json`.
    pub fn weigh(
        &self,
        built: &Path,
        stripped: &Path,
        json: &Path,
        name: &str,
    ) -> anyhow::Result<()> {
        let mut script = self.script();
        script
            .arg("report")
            .arg(built)
            .arg("--stripped")
            .arg(stripped)
            .arg("--json")
            .arg(json)
            // One word, as an application's name may begin with a dash.
            .arg(format!("--name={name}"))
            .args(["--profile", self.profile])
            .args(["--target", self.triple]);
        if self.cross {
            script.arg("--cross");
        }
        script.args(["--rustc", &self.rustc]);
        run(&mut script).with_context(|| format!("the size report of {name} failed"))
    }

    /// The sum of `reports`, a set's files.
    pub fn total(&self, reports: &[PathBuf], json: &Path, name: &str) -> anyhow::Result<()> {
        let mut script = self.script();
        script
            .arg("total")
            .args(reports)
            .arg("--json")
            .arg(json)
            .arg(format!("--name={name}"));
        run(&mut script).context("the set's total failed")
    }
}

fn run(script: &mut Command) -> anyhow::Result<()> {
    let status = script.status().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            anyhow::anyhow!(
                "--report reads the program with Python 3, and there is no python3 here"
            )
        }
        _ => anyhow::anyhow!("cannot start python3: {e}"),
    })?;
    if !status.success() {
        bail!("scripts/size_report.py ended with {status}");
    }
    Ok(())
}
