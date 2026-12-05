//! `ljos design export`: writes the module `Ljos.Design` as plain QML into a
//! directory, for an application that also runs on Qt (where the module is
//! not built in) or that wants the exact palette of its own seed colour.
//!
//! `ljos design tokens export|import`: a theme file as Design Tokens (DTCG
//! JSON) for a design tool, and back.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, bail};
use clap::{Args, Subcommand};
use ljos_design::{
    dtcg,
    module::{self, Seeds},
    palette::Seed,
    theme::{self, ThemeError},
};

#[derive(Subcommand)]
pub enum DesignCommand {
    /// Write the files of `Ljos.Design` to `<dir>/Ljos/Design`, so that a
    /// file with `<dir>` on its import path can `import Ljos.Design`.
    Export(Export),
    /// A theme file as Design Tokens (the W3C community group's JSON,
    /// 2025.10), for a design tool to read, and back.
    Tokens {
        #[command(subcommand)]
        command: TokensCommand,
    },
}

#[derive(Subcommand)]
pub enum TokensCommand {
    /// Write a theme file's roles as Design Tokens.
    Export(TokensExport),
    /// Read Design Tokens as a theme file. Nothing is written if a token
    /// is refused; a colour too faint to read is told, and written so the
    /// author can change it.
    Import(TokensImport),
}

#[derive(Args)]
pub struct TokensExport {
    /// The theme file to read.
    #[arg(default_value = theme::FILE)]
    theme: PathBuf,
    /// Where to write the tokens; without it they go to standard output.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Args)]
pub struct TokensImport {
    /// The Design Tokens file to read.
    file: PathBuf,
    /// Where to write the theme; without it it goes to standard output.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Args)]
pub struct Export {
    /// The import directory to write below.
    dir: PathBuf,
    /// The colour (`#1d4ed8`, a colour keyword) or OKLCH hue in degrees the
    /// palette grows from. Without it the module has a palette every 30°
    /// of hue and `Colors.seedHue` picks one.
    #[arg(long)]
    seed: Option<String>,
}

/// Runs `command`; the status is what the process ends with.
pub fn run(command: DesignCommand) -> anyhow::Result<i32> {
    match command {
        DesignCommand::Export(export) => export.run().map(|()| 0),
        DesignCommand::Tokens {
            command: TokensCommand::Export(export),
        } => export.run(),
        DesignCommand::Tokens {
            command: TokensCommand::Import(import),
        } => import.run(),
    }
}

impl TokensExport {
    fn run(self) -> anyhow::Result<i32> {
        let (name, text) = read(&self.theme)?;
        match theme::parse(&name, &text) {
            Ok(theme) => {
                warn(&theme.warnings);
                put(self.out.as_deref(), &dtcg::export(&theme)).map(|()| 0)
            }
            Err(errors) => Ok(refuse(&errors)),
        }
    }
}

impl TokensImport {
    fn run(self) -> anyhow::Result<i32> {
        let (name, text) = read(&self.file)?;
        let theme = match dtcg::import(&name, &text) {
            Ok(theme) => theme,
            Err(errors) => return Ok(refuse(&errors)),
        };
        warn(&theme.warnings);
        // A pair too faint to read is told and the theme written all the
        // same: the design tool's palette is the author's to change, and
        // an application refuses the theme until they do.
        if let Err(faint) = theme.check_contrast(None) {
            warn(&faint);
        }
        put(self.out.as_deref(), &theme::write(&theme)).map(|()| 0)
    }
}

/// The file's text, and its name as errors give it: the path as given.
fn read(path: &Path) -> anyhow::Result<(String, String)> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    Ok((path.display().to_string(), text))
}

/// What was read all the same but should be written otherwise, one a line.
fn warn(warnings: &[ThemeError]) {
    for w in warnings {
        eprintln!("warning: {w}");
    }
}

/// Every error, one a line, and the status of a refusal.
fn refuse(errors: &[ThemeError]) -> i32 {
    for e in errors {
        eprintln!("{e}");
    }
    1
}

fn put(out: Option<&Path>, text: &str) -> anyhow::Result<()> {
    match out {
        Some(path) => fs::write(path, text).with_context(|| format!("writing {}", path.display())),
        None => io::stdout()
            .write_all(text.as_bytes())
            .context("writing to standard output"),
    }
}

impl Export {
    fn run(self) -> anyhow::Result<()> {
        let seeds = match &self.seed {
            None => Seeds::Hues,
            Some(s) => match Seed::parse(s) {
                Some(seed) => Seeds::One(seed),
                None => bail!("--seed {s}: not a colour (#rrggbb, a keyword) or a hue in degrees"),
            },
        };
        let dir = self.dir.join(module::DIRECTORY);
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        for f in module::files(seeds) {
            let path = dir.join(&f.name);
            fs::write(&path, &f.text).with_context(|| format!("writing {}", path.display()))?;
        }
        println!("{}", dir.display());
        Ok(())
    }
}
