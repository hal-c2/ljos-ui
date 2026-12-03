//! `mise run styles:sync`: ljos_styles' manifests from the Qt Quick Controls
//! style pages on doc.qt.io (docs/research/native-styles.md, Automation).
//!
//! The docs say which controls a style draws, its attached API, enums,
//! environment variables and conf keys; the manifests record exactly that,
//! plus the fields only a person can set (a control's `fallback` and
//! `notes`, a property's `behaviour`), which a sync keeps. `--check` is
//! what the weekly workflow runs: it writes nothing and fails with the
//! difference when a new Qt changed the docs.

mod diff;
mod doc;
mod extract;
mod fetch;
mod merge;
mod qmltypes;
mod styles;

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{Context, Result, bail};
use clap::Parser;
use ljos_style_manifest::Manifest;

use crate::{fetch::Source, styles::Style};

/// The first line of every written manifest.
const HEADER: &str = "# Written by `mise run styles:sync` from doc.qt.io; fallback, notes and behaviour\n\
                      # are set by hand and kept across syncs.\n\n";

#[derive(Parser)]
#[command(
    name = "ljos-style-sync",
    about = "Writes ljos_styles' manifests from the Qt Quick Controls style pages on doc.qt.io"
)]
struct Args {
    /// Write nothing: print what the docs changed and exit 1 if anything did.
    #[arg(long)]
    check: bool,
    /// Read the docs of this Qt (`6.12`) instead of the newest.
    #[arg(long, value_name = "X.Y")]
    qt_docs_version: Option<String>,
    /// Also compare each manifest with the `.qmltypes` under this Qt `qml`
    /// directory. Prints the differences; writes nothing from them.
    #[arg(long, value_name = "DIR")]
    qmltypes: Option<PathBuf>,
    /// The manifests' directory [default: crates/ljos_styles/manifests].
    #[arg(long, value_name = "DIR")]
    manifests: Option<PathBuf>,
    /// The Basic style whose controls every manifest lists
    /// [default: crates/ljos_controls/qml/QtQuick/Controls/Basic].
    #[arg(long, value_name = "DIR")]
    basic: Option<PathBuf>,
    /// Only this style (`ios`, `macos`, `material`, `windows`,
    /// `fluentwinui3`); repeatable. Every style when not given.
    #[arg(long = "style", value_name = "NAME")]
    styles: Vec<String>,
    /// Read the pages from this directory, saved under their names on the
    /// site, instead of fetching them.
    #[arg(long, value_name = "DIR")]
    pages: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("styles:sync: {e:#}");
            ExitCode::from(2)
        }
    }
}

/// Whether the manifests match the docs and are valid. Writing, it is
/// false only when a manifest failed validation and was not written.
fn run(args: Args) -> Result<bool> {
    let version = args.qt_docs_version.as_deref();
    if let Some(v) = version
        && !is_major_minor(v)
    {
        bail!("--qt-docs-version takes major.minor, like 6.12, not {v:?}");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifests = args
        .manifests
        .unwrap_or_else(|| root.join("crates/ljos_styles/manifests"));
    let basic_dir = args
        .basic
        .unwrap_or_else(|| root.join("crates/ljos_controls/qml/QtQuick/Controls/Basic"));
    let basic = basic_controls(&basic_dir)?;

    let chosen: Vec<&Style> = if args.styles.is_empty() {
        styles::STYLES.iter().collect()
    } else {
        args.styles
            .iter()
            .map(|s| styles::find(s).with_context(|| format!("no style {s:?}")))
            .collect::<Result<_>>()?
    };

    let base = styles::base_url(version);
    let source = match args.pages {
        Some(dir) => Source::Dir(dir),
        None => Source::Web { base: base.clone() },
    };
    let read = |page: &str| source.page(page).map(|html| doc::parse(&html));
    let styles_page = read(styles::STYLES_PAGE)?;
    let conf = read(styles::CONF_PAGE)?;
    let env = read(styles::ENV_PAGE)?;

    let mut clean = true;
    for style in chosen {
        let page = read(style.page)?;
        let pages = extract::Pages {
            style: &page,
            styles: &styles_page,
            conf: &conf,
            env: &env,
        };
        let fresh = extract::manifest(style, pages, &basic, &base, version);
        let path = manifests.join(format!("{}.toml", style.id));
        let old = existing(&path)?;
        let manifest = match &old {
            Some(old) => merge::keep_hand_fields(fresh, old),
            None => fresh,
        };

        if let Err(invalid) = manifest.validate() {
            // A page the rules no longer read leaves fields empty; that is
            // drift to look at, not a manifest to write.
            println!("--- {}", path.display());
            for problem in &invalid.problems {
                println!("! {problem}");
            }
            clean = false;
            continue;
        }

        if args.check {
            let lines = match &old {
                Some(old) => diff::diff(old, &manifest),
                None => vec![format!("+ {} (no manifest yet)", path.display())],
            };
            if !lines.is_empty() {
                clean = false;
                println!("--- {}", path.display());
                for line in lines {
                    println!("{line}");
                }
            }
        } else {
            let text = format!("{HEADER}{}", manifest.to_toml_string()?);
            if fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                fs::create_dir_all(&manifests)
                    .with_context(|| format!("creating {}", manifests.display()))?;
                fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
                println!("wrote {}", path.display());
            }
        }

        if let Some(qml) = &args.qmltypes {
            // Informational only: .qmltypes describe more than the docs do
            // (private and internal members), so a difference is a lead,
            // not drift, and does not change the exit status.
            let lines = qmltypes::cross_check(&manifest, qml);
            if !lines.is_empty() {
                println!("--- {} against .qmltypes", style.name);
                for line in lines {
                    println!("? {line}");
                }
            }
        }
    }
    if args.check && clean {
        println!("styles:sync: the manifests match the docs");
    }
    Ok(clean)
}

/// The committed manifest, read as it is: an invalid one still compares.
fn existing(path: &Path) -> Result<Option<Manifest>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(
            ljos_style_manifest::parse(&text)
                .with_context(|| format!("reading {}", path.display()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// The controls Basic draws: its `.qml` files' names, sorted.
fn basic_controls(dir: &Path) -> Result<Vec<String>> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .with_context(|| format!("listing Basic's controls in {}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension().is_some_and(|x| x == "qml") {
                path.file_stem().map(|s| s.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    if names.is_empty() {
        bail!("no controls in {}", dir.display());
    }
    Ok(names)
}

fn is_major_minor(v: &str) -> bool {
    let mut parts = v.split('.');
    let digits =
        |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    digits(parts.next()) && digits(parts.next()) && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::is_major_minor;

    #[test]
    fn versions_are_major_minor() {
        assert!(is_major_minor("6.12"));
        assert!(!is_major_minor("6"));
        assert!(!is_major_minor("6.12.1"));
        assert!(!is_major_minor("six.12"));
    }
}
