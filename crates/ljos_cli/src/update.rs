//! `ljos update`: an update of an installed program's QML, made for that
//! program and checked against what it kept (docs/research/14-tree-shaking.md
//! §7, S9).
//!
//! A shaken program links only what its QML reached when it was built.
//! This compiles a directory of QML as the program's own build would
//! (its shake, root, keep patterns, styles, locales and fonts, read from
//! its kept set), writes what the update reaches into the pack, and says
//! up front whether the program takes it: `fits` and the pack written, or
//! what the program lacks and nothing written, exit status 2 (1 is an
//! update that does not compile). The
//! program checks again before it runs the pack (`ljos::App::update`), so
//! an update made some other way is refused there all the same.
//!
//! The QML is compiled against the toolkit's modules; a program whose
//! build registers native types of its own makes its updates with
//! `ljos::build::Options::write_update`, which takes its `register`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use ljos::build::{BuildError, EngineOracle, Installed, Options};

use crate::stdout::outln;

#[derive(clap::Args)]
pub struct Update {
    /// The directory of the update's QML, with the program's root file
    /// (`Main.qml`).
    dir: PathBuf,
    /// The installed program the update is for: its binary, which carries
    /// what it kept, or the `kept.json` its build wrote beside its pack.
    #[arg(long = "for", value_name = "PROGRAM")]
    program: PathBuf,
    /// Where to write the update's pack when the program takes it;
    /// without it, only say whether it does.
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
}

impl Update {
    /// 0 when the program takes the update, 2 when it does not.
    pub fn run(self) -> anyhow::Result<u8> {
        if !self.dir.is_dir() {
            bail!("{} is not a directory", self.dir.display());
        }
        let installed = installed(&self.program)?;
        let options = Options::for_installed(&installed);
        let dirs = [self.dir.as_path()];
        let engine = ljos::engine();
        let source = ljos::dev::compile(&self.dir, Some(&engine), ljos::dev::OnError::Fail)
            .with_context(|| format!("{} does not compile", self.dir.display()))?;
        let oracle = EngineOracle::from_engine(&engine);
        let (pack, wants) = match options.update_pack(&source, &dirs, &engine, &oracle) {
            Ok(made) => made,
            Err(BuildError::Unresolved { names }) => bail!(
                "{}\nnot found, so the update cannot say what it needs of the program",
                names.join("\n")
            ),
            Err(e) => bail!("the update could not be packed: {e}"),
        };
        if let Err(missing) = installed.takes(&wants) {
            outln!("does not fit {}: {missing}", self.program.display());
            return Ok(2);
        }
        let modules: Vec<&str> = wants.types.keys().map(String::as_str).collect();
        let shaken = if installed.is_shaken() {
            format!("shaken as {}", installed.shake)
        } else {
            "which keeps everything".to_owned()
        };
        outln!(
            "fits {} ({shaken}): reaches {}",
            self.program.display(),
            if modules.is_empty() {
                "no module".to_owned()
            } else {
                modules.join(", ")
            }
        );
        if let Some(out) = &self.out {
            std::fs::write(out, &pack)
                .with_context(|| format!("cannot write {}", out.display()))?;
            outln!("wrote {} ({} bytes)", out.display(), pack.len());
        }
        Ok(0)
    }
}

/// What the program at `path` kept: read out of its binary, or from the
/// `kept.json` its build wrote.
fn installed(path: &Path) -> anyhow::Result<Installed> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    if let Some(found) = Installed::find(&bytes) {
        return found.with_context(|| format!("{}'s kept set", path.display()));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        anyhow::anyhow!(
            "{} carries no kept set: give a program built with this version of Ljós, or the \
             kept.json its build wrote",
            path.display()
        )
    })?;
    Installed::from_json(text).with_context(|| format!("{} is not a kept set", path.display()))
}
