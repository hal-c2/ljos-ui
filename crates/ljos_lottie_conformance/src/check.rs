//! Scoring every case and holding the result against the baseline.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use qml_compare::image::Rgba as Picture;
use qml_compare::metric;

use crate::Error;
use crate::corpus::{self, Case};
use crate::draw;
use crate::features::{self, Feature};
use crate::lists;

/// The share of a frame's content pixels that must match its reference when
/// `tolerances.txt` names no other. Anti-aliasing is not counted against a
/// file, so what this forgives is a shape a pixel off along an edge, not a
/// wrong colour or a missing part.
pub const DEFAULT_TOLERANCE: f64 = 0.9;

/// The most differing pixels that may touch one another when
/// `tolerances.txt` names no other. A share hides a small part drawn wrong
/// in a big shape (a star's tips left sharp still matches 99 % of it); a
/// part drawn wrong leaves a patch, while what anti-aliasing leaves behind
/// that the metric does not already forgive is one or two pixels on their
/// own. Measured on the committed corpus: right files leave at most 2,
/// the smallest real fault (unrounded star tips) 5.
pub const DEFAULT_PATCH: usize = 3;

/// How far one file may be from its pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// The least share of matching content pixels.
    pub share: f64,
    /// The largest patch of differing pixels.
    pub patch: usize,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            share: DEFAULT_TOLERANCE,
            patch: DEFAULT_PATCH,
        }
    }
}

impl std::str::FromStr for Tolerance {
    type Err = ();

    /// `share [patch]`, as a line of `tolerances.txt` gives it after the name.
    fn from_str(text: &str) -> Result<Self, ()> {
        let mut words = text.split_whitespace();
        let share = words.next().ok_or(())?.parse().map_err(|_| ())?;
        let patch = match words.next() {
            Some(p) => p.parse().map_err(|_| ())?,
            None => DEFAULT_PATCH,
        };
        if words.next().is_some() || !(0.0..=1.0).contains(&share) {
            return Err(());
        }
        Ok(Self { share, patch })
    }
}

/// What to check and where the lists are.
#[derive(Clone, Debug)]
pub struct Options {
    pub corpus: PathBuf,
    pub references: PathBuf,
    /// The corpus's own known list, whose names are the corpus's.
    pub known: PathBuf,
    /// Whether the `known.txt` of each directory under the corpus counts
    /// too. Off when a list is given on the command line: that one list
    /// then stands for all of them.
    pub nested: bool,
    pub tolerances: PathBuf,
    pub schema: PathBuf,
    pub feature: Option<Feature>,
    pub update: bool,
    /// Where to put reference | Ljós | difference pictures of each failure.
    pub pictures: Option<PathBuf>,
}

impl Options {
    /// The lists in the corpus, references beside the files.
    #[must_use]
    pub fn new(corpus: PathBuf) -> Self {
        Self {
            references: corpus.clone(),
            known: corpus.join("known.txt"),
            nested: true,
            tolerances: corpus.join("tolerances.txt"),
            schema: corpus.join("schema.txt"),
            corpus,
            feature: None,
            update: false,
            pictures: None,
        }
    }
}

/// How one file did.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub name: String,
    pub features: BTreeSet<Feature>,
    pub right: bool,
    /// Why it is wrong; empty when it is right.
    pub why: String,
    /// The lowest score over its frames and the frame it was at.
    pub worst: Option<(f64, u32)>,
}

/// The run, held against the baseline.
#[derive(Debug, Default)]
pub struct Verdict {
    pub outcomes: Vec<Outcome>,
    /// The baseline as it was read.
    pub known: BTreeMap<String, String>,
    /// Wrong and not listed.
    pub new: Vec<String>,
    /// Right and still listed.
    pub fixed: Vec<String>,
    /// Listed and not in the corpus.
    pub stale: Vec<String>,
    /// Entries written by `--update`.
    pub written: Option<usize>,
    /// How many files have limits of their own in a `tolerances.txt`.
    pub own_tolerances: usize,
}

impl Verdict {
    /// The process's exit status: the baseline and the corpus agree, or the
    /// baseline was just made to.
    #[must_use]
    pub fn status(&self) -> i32 {
        let agrees = self.new.is_empty() && self.fixed.is_empty() && self.stale.is_empty();
        i32::from(!(agrees || self.written.is_some()))
    }

    /// Whether `outcome` fails as its known line says it does.
    #[must_use]
    pub fn known_failure(&self, outcome: &Outcome) -> bool {
        !outcome.right
            && self.known.contains_key(&outcome.name)
            && !self.new.contains(&outcome.name)
    }
}

/// Runs the check.
pub fn run(options: &Options) -> Result<Verdict, Error> {
    let at = |path: &Path| {
        let path = path.to_owned();
        move |source| Error::Io { path, source }
    };
    let cases = corpus::cases(&options.corpus, &options.references).map_err(at(&options.corpus))?;
    let known_tree = lists::read_tree(&options.corpus, &options.known, "known.txt", options.nested)
        .map_err(at(&options.known))?;
    let known = known_tree.rests();
    let tolerances = lists::read_tree(&options.corpus, &options.tolerances, "tolerances.txt", true)
        .map_err(at(&options.tolerances))?
        .rests();
    let schema = lists::read(&options.schema).map_err(at(&options.schema))?;
    if let Some(dir) = &options.pictures {
        std::fs::create_dir_all(dir).map_err(at(dir))?;
    }

    let mut chosen = Vec::new();
    for case in &cases {
        let bytes = std::fs::read(&case.file).map_err(at(&case.file))?;
        let found = serde_json::from_slice(&bytes)
            .map(|json| features::of(&json))
            .unwrap_or_default();
        if options.feature.is_some_and(|f| !found.contains(&f)) {
            continue;
        }
        let tolerance = match tolerances.get(&case.name) {
            Some(t) => t.parse().map_err(|_| Error::Tolerance {
                name: case.name.clone(),
                value: t.clone(),
            })?,
            None => Tolerance::default(),
        };
        chosen.push((case, bytes, found, tolerance));
    }
    let scored = in_parallel(&chosen, |(case, bytes, _, tolerance)| {
        score(case, bytes, *tolerance, options.pictures.as_deref())
    });

    let mut outcomes = Vec::new();
    for ((case, _, found, _), outcome) in chosen.into_iter().zip(scored) {
        let mut outcome = outcome?;
        outcome.features = found;
        if outcome.right && !schema.is_empty() {
            match schema.get(&case.name).map(String::as_str) {
                Some("valid") => {}
                Some(said) => {
                    outcome.right = false;
                    outcome.why = format!("schema: {}", said.trim_start_matches("invalid").trim());
                }
                None => {
                    outcome.right = false;
                    outcome.why =
                        "not in schema.txt (mise run lottie:conformance --schema)".to_owned();
                }
            }
        }
        outcomes.push(outcome);
    }

    let mut verdict = Verdict {
        new: outcomes
            .iter()
            .filter(|o| !o.right && !known_for(&known, o))
            .map(|o| o.name.clone())
            .collect(),
        fixed: outcomes
            .iter()
            .filter(|o| o.right && known.contains_key(&o.name))
            .map(|o| o.name.clone())
            .collect(),
        // A run limited to one feature does not see the rest of the corpus.
        stale: if options.feature.is_none() {
            let names: BTreeSet<&str> = cases.iter().map(|c| c.name.as_str()).collect();
            known
                .keys()
                .filter(|k| !names.contains(k.as_str()))
                .cloned()
                .collect()
        } else {
            Vec::new()
        },
        own_tolerances: outcomes
            .iter()
            .filter(|o| tolerances.contains_key(&o.name))
            .count(),
        outcomes,
        known,
        written: None,
    };

    if options.update {
        let mut next = verdict.known.clone();
        for name in &verdict.stale {
            next.remove(name);
        }
        for outcome in &verdict.outcomes {
            if outcome.right {
                next.remove(&outcome.name);
            } else if !next.contains_key(&outcome.name) || verdict.new.contains(&outcome.name) {
                next.insert(outcome.name.clone(), outcome.why.clone());
            }
        }
        verdict.written = Some(next.len());
        write_known(options, &known_tree, &next)?;
    }
    Ok(verdict)
}

/// Whether `outcome`'s failure is the one its known line names. A line that
/// only says the schema finds the file invalid was written while the file was
/// drawn right, so a file drawn wrong after it is a new failure: the schema
/// alone must not hide what the pixels say.
fn known_for(known: &BTreeMap<String, String>, outcome: &Outcome) -> bool {
    known.get(&outcome.name).is_some_and(|rest| {
        lists::cause(rest) != Some("schema") || outcome.why.starts_with("schema:")
    })
}

/// Writes `next` back, each line to the list it was read from, a new one to
/// the nearest list above its file. A list there was is written even when
/// it is left empty, so its header says what it is for.
fn write_known(
    options: &Options,
    tree: &lists::Tree,
    next: &BTreeMap<String, String>,
) -> Result<(), Error> {
    let mut by_list: BTreeMap<PathBuf, BTreeMap<String, String>> = BTreeMap::new();
    for (_, list) in &tree.lists {
        by_list.entry(list.clone()).or_default();
    }
    if options.known.is_file() {
        by_list.entry(options.known.clone()).or_default();
    }
    for (name, rest) in next {
        let (list, local) = match tree.entries.get(name) {
            Some((_, list)) => {
                let dir = tree
                    .lists
                    .iter()
                    .find(|(_, l)| l == list)
                    .map_or("", |(dir, _)| dir.as_str());
                (list.as_path(), name.strip_prefix(dir).unwrap_or(name))
            }
            None => {
                let (dir, list) = tree.list_for(name, &options.known);
                (list, name.strip_prefix(dir).unwrap_or(name))
            }
        };
        by_list
            .entry(list.to_owned())
            .or_default()
            .insert(local.to_owned(), rest.clone());
    }
    for (list, entries) in by_list {
        lists::write(&list, lists::KNOWN_HEADER, &entries).map_err(|source| Error::Io {
            path: list.clone(),
            source,
        })?;
    }
    Ok(())
}

/// `work` on every item, on as many threads as the machine has, the results
/// in the items' order. Each file is drawn on its own and the pictures are
/// big, so the run is as fast as the cores allow.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(items.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            return done;
                        };
                        done.push((i, work(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, r)| r).collect()
}

/// Draws every referenced frame of `case` and scores it.
fn score(
    case: &Case,
    bytes: &[u8],
    tolerance: Tolerance,
    pictures: Option<&Path>,
) -> Result<Outcome, Error> {
    let mut outcome = Outcome {
        name: case.name.clone(),
        features: BTreeSet::new(),
        right: false,
        why: String::new(),
        worst: None,
    };
    if case.references.is_empty() {
        outcome.why = "no reference pictures (mise run lottie:conformance --oracle)".to_owned();
        return Ok(outcome);
    }
    let comp = match draw::load(bytes) {
        Ok(comp) => comp,
        Err(e) => {
            outcome.why = format!("does not load: {e}");
            return Ok(outcome);
        }
    };
    // A frame is worse when it is wrong and the other is not, then when its
    // share is lower, then when its patch is bigger.
    let mut worst: Option<(Frame, [Picture; 3])> = None;
    for (frame, path) in &case.references {
        let reference = Picture::read(path).map_err(|e| Error::Picture {
            path: path.clone(),
            why: e.to_string(),
        })?;
        let ours = match draw::frame(&comp, f64::from(*frame), reference.width, reference.height) {
            Ok(p) => p,
            Err(e) => {
                outcome.why = format!("frame {frame}: {e}");
                return Ok(outcome);
            }
        };
        let (ours, reference) = (draw::on_white(&ours), draw::on_white(&reference));
        let Ok(scored) = metric::compare(&ours, &reference, metric::DEFAULT_THRESHOLD) else {
            unreachable!("drawn at the reference's size");
        };
        let this = Frame {
            frame: *frame,
            share: scored.content,
            patch: largest_patch(&scored.diff),
        };
        if worst.as_ref().is_none_or(|w| this.worse(&w.0, tolerance)) {
            worst = Some((this, [reference, ours, scored.diff]));
        }
    }
    let Some((worst, [reference, ours, diff])) = worst else {
        unreachable!("references are not empty");
    };
    let Frame {
        frame,
        share,
        patch,
    } = worst;
    outcome.worst = Some((share, frame));
    outcome.right = worst.right(tolerance);
    if !outcome.right {
        outcome.why = if share < tolerance.share {
            format!("score {share:.3} at frame {frame}")
        } else {
            format!("{patch} differing pixels together at frame {frame} (score {share:.3})")
        };
        if let Some(dir) = pictures {
            let path = dir.join(picture_name(&case.name));
            draw::side_by_side([&reference, &ours, &diff])
                .write(&path)
                .map_err(|e| Error::Picture {
                    path,
                    why: e.to_string(),
                })?;
        }
    }
    Ok(outcome)
}

/// One frame's score.
#[derive(Clone, Copy)]
struct Frame {
    frame: u32,
    share: f64,
    patch: usize,
}

impl Frame {
    fn right(&self, tolerance: Tolerance) -> bool {
        self.share >= tolerance.share && self.patch <= tolerance.patch
    }

    fn worse(&self, than: &Self, tolerance: Tolerance) -> bool {
        match (self.right(tolerance), than.right(tolerance)) {
            (false, true) => true,
            (true, false) => false,
            _ => {
                (self.share, std::cmp::Reverse(self.patch))
                    < (than.share, std::cmp::Reverse(than.patch))
            }
        }
    }
}

/// The most pixels the metric found different (its diff paints them pure
/// red; same pixels are grey, anti-aliased ones yellow) that touch one
/// another, corners included.
fn largest_patch(diff: &Picture) -> usize {
    let (w, h) = (diff.width as usize, diff.height as usize);
    let different = |i: usize| diff.data[4 * i..4 * i + 3] == [255, 0, 0];
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    let mut largest = 0;
    for start in 0..w * h {
        if seen[start] || !different(start) {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut size = 0;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % w, i / w);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let n = ny * w + nx;
                    if !seen[n] && different(n) {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
        largest = largest.max(size);
    }
    largest
}

/// A flat file name for a case's picture.
#[must_use]
pub fn picture_name(name: &str) -> String {
    let stem = name.strip_suffix(".json").unwrap_or(name);
    format!("{}.png", stem.replace('/', "__"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diff picture from rows of `.` (same), `r` (different) and `y`
    /// (anti-aliased).
    fn diff(rows: &[&str]) -> Picture {
        let data = rows
            .iter()
            .flat_map(|row| row.chars())
            .flat_map(|c| match c {
                'r' => [255, 0, 0, 255],
                'y' => [255, 255, 0, 255],
                _ => [200, 200, 200, 255],
            })
            .collect();
        Picture {
            width: rows[0].len() as u32,
            height: rows.len() as u32,
            data,
        }
    }

    #[test]
    fn a_patch_counts_pixels_that_touch_at_corners_too() {
        assert_eq!(largest_patch(&diff(&["r...", ".r..", "...r", "...r"])), 2);
        assert_eq!(largest_patch(&diff(&["r...", ".r..", "..r.", "...."])), 3);
        assert_eq!(largest_patch(&diff(&["yy..", "yy..", "....", "..r."])), 1);
        assert_eq!(largest_patch(&diff(&["....", "...."])), 0);
    }

    #[test]
    fn a_tolerance_is_a_share_and_maybe_a_patch() {
        let t = |s: &str| s.parse::<Tolerance>();
        assert_eq!(
            t("0.8"),
            Ok(Tolerance {
                share: 0.8,
                patch: DEFAULT_PATCH
            })
        );
        assert_eq!(
            t("0.8 12"),
            Ok(Tolerance {
                share: 0.8,
                patch: 12
            })
        );
        assert_eq!(t(""), Err(()));
        assert_eq!(t("most"), Err(()));
        assert_eq!(t("1.5"), Err(()));
        assert_eq!(t("0.8 12 3"), Err(()));
    }

    #[test]
    fn a_wrong_frame_is_worse_than_a_right_one_with_a_lower_share() {
        let t = Tolerance::default();
        let low_but_right = Frame {
            frame: 0,
            share: 0.95,
            patch: 0,
        };
        let high_but_patchy = Frame {
            frame: 1,
            share: 0.99,
            patch: 9,
        };
        assert!(high_but_patchy.worse(&low_but_right, t));
        assert!(!low_but_right.worse(&high_but_patchy, t));
    }
}
