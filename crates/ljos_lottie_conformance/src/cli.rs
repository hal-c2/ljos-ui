//! The command line, as a function of its arguments and the directory they
//! are relative to, so the feature ledger can run it in-process.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use crate::check::{self, Options};
use crate::corpus;
use crate::features::{self, Feature};
use crate::{Error, draw, report};

#[derive(Parser)]
#[command(
    name = "ljos-lottie-conformance",
    about = "Scores Ljós's Lottie drawing against reference pictures, per format feature"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Draw every file of a corpus at its reference frames and hold the
    /// result against the known failures. Exits 1 on a new failure, a known
    /// one that now passes, or a listed file that is gone.
    Check {
        corpus: PathBuf,
        /// The known failures, standing for every list [default:
        /// <corpus>/known.txt and the known.txt of each directory under it].
        #[arg(long)]
        known: Option<PathBuf>,
        /// Where the reference pictures are [default: the corpus].
        #[arg(long)]
        references: Option<PathBuf>,
        /// Only files that use this feature.
        #[arg(long)]
        feature: Option<String>,
        /// Rewrite the known failures to match, keeping their reasons.
        #[arg(long)]
        update: bool,
        /// Write reference | Ljós | difference pictures of each failure here.
        #[arg(long)]
        pictures: Option<PathBuf>,
        /// Also write the report, with a line for every file, to this file.
        #[arg(long)]
        report: Option<PathBuf>,
    },
    /// Print the reference renderer's plan for the files that have no
    /// references: the frame after the first, the middle and the last of
    /// each.
    Plan {
        corpus: PathBuf,
        /// Where the pictures go [default: the corpus].
        #[arg(long)]
        references: Option<PathBuf>,
        /// The longer side of each picture, in pixels.
        #[arg(long, default_value_t = 256)]
        size: u32,
    },
    /// Count the features the Lottie files under some directories use, and
    /// how many of them Ljós loads: the order fixes are worth making in.
    Usage { dirs: Vec<PathBuf> },
}

/// Runs the command line `args` (the program's name first) with relative
/// paths taken from `cwd`. Returns the exit status and what to print.
pub fn run<I, T>(args: I, cwd: &Path) -> (i32, String)
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => return (e.exit_code(), e.render().to_string()),
    };
    let at = |p: PathBuf| cwd.join(p);
    let result = match cli.command {
        Command::Check {
            corpus,
            known,
            references,
            feature,
            update,
            pictures,
            report: report_file,
        } => (|| {
            let feature = match feature {
                Some(name) => Some(Feature::named(&name).ok_or(Error::Feature(name))?),
                None => None,
            };
            let mut options = Options::new(at(corpus));
            if let Some(known) = known {
                options.known = at(known);
                options.nested = false;
            }
            if let Some(references) = references {
                options.references = at(references);
            }
            options.feature = feature;
            options.update = update;
            options.pictures = pictures.map(at);
            let verdict = check::run(&options)?;
            let text = report::text(&verdict);
            if let Some(file) = report_file.map(at) {
                let full = format!("{text}\n{}", report::files(&verdict));
                std::fs::write(&file, full).map_err(|source| Error::Io { path: file, source })?;
            }
            Ok((verdict.status(), text))
        })(),
        Command::Plan {
            corpus,
            references,
            size,
        } => {
            let corpus = at(corpus);
            let references = references.map_or_else(|| corpus.clone(), at);
            plan(&corpus, &references, size).map(|text| (0, text))
        }
        Command::Usage { dirs } => usage(&dirs.into_iter().map(at).collect::<Vec<_>>()),
    };
    result.unwrap_or_else(|e| (2, format!("{e}\n")))
}

/// One reference renderer line per frame to draw.
fn plan(corpus: &Path, references: &Path, size: u32) -> Result<String, Error> {
    let cases = corpus::cases(corpus, references).map_err(|source| Error::Io {
        path: corpus.to_owned(),
        source,
    })?;
    let mut out = String::new();
    for case in cases.iter().filter(|c| c.references.is_empty()) {
        let Ok(json) = std::fs::read(&case.file)
            .map_err(drop)
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).map_err(drop))
        else {
            continue;
        };
        let num = |k| json.get(k).and_then(serde_json::Value::as_f64);
        let (Some(w), Some(h), Some(ip), Some(op)) = (num("w"), num("h"), num("ip"), num("op"))
        else {
            continue;
        };
        let scale = f64::from(size) / w.max(h);
        let (pw, ph) = (
            ((w * scale).round() as u32).max(1),
            ((h * scale).round() as u32).max(1),
        );
        let last = (op - 1.0).max(ip);
        // The frame after the first: many files fade or grow in from
        // nothing, and a blank first frame checks nothing.
        let first = if last >= ip.ceil() + 1.0 {
            ip.ceil() + 1.0
        } else {
            ip.ceil()
        };
        let mut frames = vec![first, ((ip + last) / 2.0).floor().max(first), last.floor()];
        frames.dedup();
        let stem = case.name.strip_suffix(".json").unwrap_or(&case.name);
        for frame in frames {
            let frame = frame.max(0.0) as u32;
            let picture = references.join(format!("{stem}-{frame:02}.png"));
            let _ = writeln!(
                out,
                "{}\t{frame}\t{pw}\t{ph}\t{}",
                case.file.display(),
                picture.display()
            );
        }
    }
    Ok(out)
}

fn usage(dirs: &[PathBuf]) -> Result<(i32, String), Error> {
    let mut files = Vec::new();
    for dir in dirs {
        corpus::walk(dir, &mut files).map_err(|source| Error::Io {
            path: dir.clone(),
            source,
        })?;
    }
    let mut counts: BTreeMap<Feature, usize> = BTreeMap::new();
    let (mut lottie, mut loads) = (0usize, 0usize);
    for file in &files {
        let Ok(bytes) = std::fs::read(file) else {
            continue;
        };
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        if json.get("layers").is_none() {
            continue;
        }
        lottie += 1;
        if draw::load(&bytes).is_ok() {
            loads += 1;
        }
        for feature in features::of(&json) {
            *counts.entry(feature).or_default() += 1;
        }
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = format!("{lottie} Lottie files, {loads} load in Ljós\n\n");
    out.push_str("| Feature | Files | Share |\n|---|---:|---:|\n");
    for (feature, n) in rows {
        let share = 100.0 * n as f64 / lottie.max(1) as f64;
        let _ = writeln!(out, "| {} | {n} | {share:.0} % |", feature.name());
    }
    Ok((0, out))
}
