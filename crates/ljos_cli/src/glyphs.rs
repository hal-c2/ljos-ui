//! `ljos glyphs`: bake the glyphs a program reaches, for a device that
//! lays text out with no shaper (`ljos_glyphs`; docs/research/
//! 16-small-devices.md, "Baked glyphs").
//!
//! The program's directory is compiled and its reach found as a shaken
//! build finds it (`ljos check --reaches`). The characters are those a
//! shaken build keeps of its fonts (`Options::kept_characters`): what its
//! strings, its catalogues of the locales `--locale` names and its
//! formatting write. The text styles are the default and those its `font`
//! groups write. The fonts are the engine's bundled ones and every font
//! file under the directory.
//!
//! | To | What |
//! |---|---|
//! | stdout | `face <style>: <n> glyphs, <bytes> B of masks`, one a style, then `bake <bytes> B (<faces> faces, <characters> characters, <pairs> kerning pairs)` and `wrote <file>` |
//! | stderr | `<file>:<line>:<column>: error: …` for a style computed while the program runs, `warning: …` for a size written that the bake leaves out or the runtime takes as unset, and for what the bake draws otherwise than the full engine |
//!
//! | Status | Means |
//! |---|---|
//! | 0 | The bake is written. |
//! | 1 | A style the bake cannot know; nothing is written. |
//!
//! The bake is written beside `--out` and renamed over it: a link there is
//! replaced, not written through, and a bake that stops halfway leaves the
//! one before it whole.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::stderr;
use anyhow::{Context as _, bail};
use clap::Args;
use ljos::build::{Options, Shake};
use ljos_compiler::Code;
use ljos_glyphs::Coverage;
use ljos_glyphs_bake::{LARGEST_SIZE, Request, Severity, Style, bake};

use crate::stdout::outln;

#[derive(Args)]
pub struct Glyphs {
    /// The program's directory.
    dir: PathBuf,
    /// Where to write the bake.
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// The root component, a file of the directory without its extension.
    #[arg(long, default_value = "Main", value_name = "NAME")]
    root: String,
    /// A locale whose catalogue the program carries (as the bundle's
    /// `--locale`); the characters of its translations are baked.
    #[arg(long, value_name = "LOCALE")]
    locale: Vec<String>,
    /// A style to bake besides those the program writes, as
    /// `PIXELS[:WEIGHT][:italic]` (`20:700`). Naming one makes a style
    /// computed while the program runs a warning, not an error: the
    /// author has said what to bake.
    #[arg(long, value_name = "STYLE")]
    style: Vec<String>,
    /// Keep eight bits of coverage a pixel instead of four.
    #[arg(long)]
    a8: bool,
    /// Also list the characters no font draws as one glyph and the pairs
    /// the full engine joins into one.
    #[arg(long)]
    report: bool,
}

fn parse_style(text: &str) -> anyhow::Result<Style> {
    let mut parts = text.split(':');
    let px: u32 = parts
        .next()
        .and_then(|p| p.parse().ok())
        .filter(|&p| (1..=LARGEST_SIZE).contains(&p))
        .with_context(|| {
            format!("--style {text}: a size in whole pixels, 1 to {LARGEST_SIZE}, comes first")
        })?;
    let mut style = Style {
        family: String::new(),
        size_64: px * 64,
        weight: 400,
        italic: false,
    };
    for part in parts {
        match part {
            "italic" => style.italic = true,
            weight => {
                style.weight = weight
                    .parse()
                    .ok()
                    .filter(|w| (1..=1000).contains(w))
                    .with_context(|| format!("--style {text}: {weight} is not a weight"))?;
            }
        }
    }
    Ok(style)
}

fn is_font(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["ttf", "otf", "ttc", "woff", "woff2"]
            .iter()
            .any(|f| e.eq_ignore_ascii_case(f))
    })
}

impl Glyphs {
    /// Does the work and gives the exit status.
    pub fn run(&self) -> anyhow::Result<i32> {
        let dir = self.dir.as_path();
        if !dir.is_dir() {
            bail!("{} is not a directory", dir.display());
        }
        let more = self
            .style
            .iter()
            .map(|s| parse_style(s))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let mut options = Options::new()
            .without_sources()
            .with_root(self.root.as_str())
            .with_shake(Shake::Types);
        if !self.locale.is_empty() {
            options = options.with_locales(self.locale.iter().map(String::as_str));
        }
        let source = options
            .compile_source(&[dir])
            .with_context(|| format!("{} does not compile", dir.display()))?;
        let analysis = options.analyse(&source, &[dir], &ljos_front::QtTypeOracle);
        // Only what is said of sizes is the bake's: the rest `ljos check`
        // says.
        for finding in &analysis.findings {
            if finding.diagnostic.code == Code::FontSize {
                stderr::line(&finding.line(&finding.file));
            }
        }
        let reach = analysis.reach;
        let characters: BTreeSet<char> = options
            .kept_characters(&[dir], &reach)
            .with_context(|| format!("cannot read the catalogues under {}", dir.display()))?;
        let (mut request, diagnostics) = Request::from_reach(&reach, characters, &more);
        if self.a8 {
            request.coverage = Coverage::A8;
        }
        let mut fonts = Vec::new();
        crate::walk::files_below(dir, is_font, &mut fonts)
            .with_context(|| format!("searching {}", dir.display()))?;
        fonts.sort();
        for font in &fonts {
            request
                .fonts
                .push(std::fs::read(font).with_context(|| format!("reading {}", font.display()))?);
        }
        for d in &diagnostics {
            stderr::line(&d.to_string());
        }
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Ok(1);
        }
        let baked = bake(&request).context("baking the glyphs")?;
        let report = &baked.report;
        for d in &report.diagnostics {
            stderr::line(&d.to_string());
        }
        for face in &report.faces {
            outln!(
                "face {}: {} glyphs, {} B of masks",
                face.style,
                face.glyphs,
                face.mask_bytes
            );
        }
        outln!(
            "bake {} B ({} faces, {} characters, {} kerning pairs)",
            report.bytes,
            report.faces.len(),
            request.characters.len(),
            report.kerning_pairs
        );
        if self.report {
            outln!(
                "masks at four bits {} B, at eight {} B",
                report.bytes_a4,
                report.bytes_a8
            );
            let unbaked: Vec<String> = report
                .unbaked
                .iter()
                .map(|c| format!("U+{:04X}", u32::from(*c)))
                .collect();
            outln!(
                "not one glyph: {}",
                if unbaked.is_empty() {
                    "none".into()
                } else {
                    unbaked.join(" ")
                }
            );
            let joined: Vec<String> = report
                .ligatures
                .iter()
                .map(|(a, b)| format!("{a}{b}"))
                .collect();
            outln!(
                "joined by the full engine: {}",
                if joined.is_empty() {
                    "none".into()
                } else {
                    joined.join(" ")
                }
            );
        }
        replace(&self.out, &baked.bytes)
            .with_context(|| format!("writing {}", self.out.display()))?;
        outln!("wrote {}", self.out.display());
        Ok(0)
    }
}

/// Writes `bytes` to `path` whole: to a new file beside it, renamed over
/// it. A checkout's `path` may be a link to anywhere, which a rename
/// replaces where a write would follow it; a write that stops halfway
/// leaves what was there.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("names no file"))?
        .to_string_lossy();
    // A new file each try: one there already, a link included, is left
    // alone.
    let mut tries = 0u32;
    let (part, mut file) = loop {
        let part = dir.join(format!(".{name}.{}.{tries}.part", std::process::id()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
        {
            Ok(file) => break (part, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 64 => tries += 1,
            Err(e) => return Err(e),
        }
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    written
        .and_then(|()| std::fs::rename(&part, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
}

#[cfg(test)]
mod tests {
    use super::{parse_style, replace};

    #[test]
    fn a_bake_replaces_what_is_there_whole() {
        let dir = tempfile::tempdir().expect("a directory");
        let out = dir.path().join("glyphs.bin");
        std::fs::write(&out, b"the bake before").expect("written");
        replace(&out, b"the bake").expect("replaced");
        assert_eq!(std::fs::read(&out).expect("read"), b"the bake");
        // Nothing of the write is left beside it.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .expect("listed")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(names, ["glyphs.bin"]);
        // One that cannot be renamed into place leaves nothing either.
        let taken = dir.path().join("taken");
        std::fs::create_dir(&taken).expect("made");
        std::fs::write(taken.join("in"), b"x").expect("written");
        assert!(replace(&taken, b"the bake").is_err());
        assert!(taken.join("in").exists());
        assert_eq!(std::fs::read_dir(dir.path()).expect("listed").count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_where_the_bake_goes_is_replaced_not_followed() {
        let dir = tempfile::tempdir().expect("a directory");
        let elsewhere = dir.path().join("elsewhere.txt");
        std::fs::write(&elsewhere, b"not a bake").expect("written");
        let out = dir.path().join("glyphs.bin");
        std::os::unix::fs::symlink(&elsewhere, &out).expect("linked");
        replace(&out, b"the bake").expect("replaced");
        assert_eq!(std::fs::read(&elsewhere).expect("read"), b"not a bake");
        assert!(!std::fs::symlink_metadata(&out).expect("there").is_symlink());
        assert_eq!(std::fs::read(&out).expect("read"), b"the bake");
    }

    #[test]
    fn a_style_too_large_to_measure_is_refused() {
        // In 1/64 pixel these pass a u32: never wrap to a small size.
        assert!(parse_style("67108876").is_err());
        assert!(parse_style("100000000:700").is_err());
        assert_eq!(parse_style("20:700").unwrap().size_64, 20 * 64);
    }
}
