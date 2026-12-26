//! `ljos migrate`: rewrites files written in Qt's QML in Ljós's own API
//! (`Ljos.Ui`), with the edits `--compat=lower` makes as a file loads
//! (docs/DIALECT.md, docs/adr/0004-compat-lowering-before-the-ir.md). The
//! two are one pass, so a migrated file compiles to the program a lowered
//! run compiled. It is written as a file in Ljós's API is: each import on a
//! line of its own, and typed where its scripts already keep the checker's
//! rules. Where they do not, it says `pragma Scripts: JavaScript`, so they
//! are not held to the rules until a person types them and takes the pragma
//! out; `ljos check` without it says what to change.
//!
//! | To | What |
//! |---|---|
//! | stdout | `renamed <module> to <name>.lts, and the imports that name it in <files>; files outside <directory> were not looked in` (or `would rename`) first, for each `.ts` module that uses Ljós's `match` or `is` (`ts-lts-syntax`), or `kept <module>: it would be renamed to <name>.lts, but <name>.lts is in the way`; then, for a project with an `.lts` module, `wrote tsconfig.json`, `extended tsconfig.json with ./.ljos/tsconfig.base.json` or `added "." and ".ljos/types" to the rootDirs of tsconfig.json` (or `would write`, `would extend`, `would add`) where its `tsconfig.json` does not let stock TypeScript read them (`tsconfig-lts`); then, with `--catalogue`, `wrote <xx.po>` (or `would write`); then `lowered <file> (N edits)` (or `would lower`) for each file the pass lowers, then `wrote <module>` (or `would write`) for each module beside it the lowered file imports, and `scripts of <file> stay JavaScript: typed, ljos check finds N` where its scripts break the checker's rules, then `renamed <file> to <Name>.ljos, and what names it in <files>; files outside <directory> were not looked in` (or `would rename`, or `kept <file>: it would be renamed to <Name>.ljos, but <Name>.ljos is in the way`) for it and for each `.qml` file already in Ljós's API (docs/DIALECT.md §4.23), after `lowered <file> (N edits)` where its import of a Qt module whose types a Ljós module has under their names was taken out, or `kept <file>:<line>:<column>: it imports `<module>` beside Ljós's API, …` where it imports one Ljós's API names otherwise, or `kept <file>:<line>:<column>: it names `<Q>.<Name>`, …` where it names a type under a Qt import's name that Ljós's API has not, or has otherwise, `kept <file>:<line>:<column>: <why>` for each it cannot lower whole (with `--all-reasons` followed by `  and <file>:<line>:<column>: <why>` for each other reason; a file that imports `QtTest` is kept as a test, which stays `.qml`), and after each rename `<file> is named in <files>, which are not rewritten: name <Name>.ljos there` where files below the directory that the rename does not rewrite name it, then `N files, M lowered, K kept` |
//! | `--json <FILE>` | `{files, lowered, kept, report}`: for each file `{file, status: "lowered", edits}` (with `--write`, once it is written), `{file, status: "failed", error}` where it could not be read, a module it imports would overwrite another file, or it, a module it imports or a file that names it cannot be written, or `{file, status: "kept", reasons: [{line, column, reason, cascade}]}`, `cascade` the file that keeps this one, or null |
//! | stderr | `<file>: <error>` for a file that could not be read or written, with `<file> is left as it is` where another is meant (one that a file kept as its `.ljos` name is taken names, too: `<file>: it is not written, as <Name>.ljos is in the way`), then, where a write failed once others were made, or the `tsconfig.json` cannot be written, `no file is lowered: what was written is put back as it was` (`no file would be lowered` without `--write`), or `<file>: could not be put back: <error>` for each that is not (one changed since it was written is left so) and `no file is lowered, but the files named above are not as they were`; a file someone saved while the run went on fails it so, as `<file>: it was changed after it was read, and is left with that change; run this again` (or `after it was written`); `stopped by <signal>` first where Ctrl-C or `kill` ended the run; `<note>: a `ljos migrate --write` was stopped here; what it had written is put back as it was` before all else where one was (a dry run says to run it with `--write`, and does nothing), and `<note>: another `ljos migrate --write` is running here` where one goes on; `<file>: it was saved again after it was renamed; <Name>.ljos is made from what it held before`; or a catalogue that could not be read (nothing is done then), or a module that would overwrite another file, or a description of the program's types that could not be read (one found beside the files is named with its directory) |
//!
//! A file's constant `ListModel`s are written as typed lists, with their
//! row types in `<File>.rows.ts` beside it (docs/DIALECT.md §4.8). A file
//! of that name that is not that module is left as it is, and so is the
//! file that would import it.
//!
//! A file is lowered with the files it names and that name it (`qml_compat::group`). When that
//! group holds a file that was not named, none of it is written: the named file is kept, saying
//! which file to name too, as the one would be renamed to match the other lowered while the other
//! stays Qt's. A file is read with the project of its directory, or, in a module's directory, of
//! the directory the module is imported from. The files of a group that were not named are looked
//! for below those projects, each read with its project, and below the directory the command
//! runs in, where only a file that imports a named file's directory (by its path or its module) is
//! read: a file that imports one named from anywhere else is not seen.
//!
//! Files that use one another are written together: what each needs is tried before any is
//! touched, and one that cannot be written, or whose new name cannot be, stays Qt's with the files
//! the pass keeps for it. One already in Ljós's API stays as it is, alone. Where a write fails
//! even so, all the run wrote is put back, the `.ts` modules it renamed and `tsconfig.json` too
//! (`plan.rs`), but for a file someone changed in the meantime, which is named; the generated
//! `.ljos/` is written last, once the rest is. A run that is stopped is put back too, by itself or
//! by the next run, from the note it keeps (`record.rs`). A file left as another has its `.ljos` name is not
//! written either: a file or module whose rename would rewrite it keeps its name.
//!
//! A `.qml` file in Ljós's API imports `Ljos.Ui`, or only modules of Ljós's API, or uses `match`
//! or `is`; one that imports `Ljos.Core` (say) beside `QtQuick` is Qt's, and lowers to one import
//! of each Ljós module. The program's own modules are found on its import path, each `-I DIR`
//! beside the directory itself: a module there, `.qml` or `.ljos`, is the program's, not one of
//! Qt's that is not lowered yet. A renamed file's name is rewritten in the `qmldir` beside it,
//! in its type lines and its `# block` lines.
//!
//! | Status | Means |
//! |---|---|
//! | 0 | Every file was read (a kept file is not a failure: it runs as written). |
//! | 2 | A file could not be read or written, or a directory read as a project; the others were still handled. Or a file the command would rename to `<Name>.ljos` (lowered whole, or already in Ljós's API) was kept, untouched, as another file has that name; a file kept for another reason gives that reason and leaves the status alone. Or the program's types could not be read, and nothing was. Or someone saved a file while the run went on, or a run that was stopped left something that is not put back. |
//! | 130, 143 | The run was ended by SIGINT or SIGTERM, and what it wrote is put back. |

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use clap::Args;
use ljos::dev::EngineOracle;
use ljos_compiler::{
    Project, Roots,
    rename::QtImports,
    roots::{absolute, file_key},
    staged::writable,
};
use ljos_front::{TypeOracle, project::ControlsStyle};
use qml_compat::Outcome;

use crate::render::oracle_for_modules;
use crate::stdout::outln;
use crate::walk::{files_below, is_qml};

mod catalogue;
mod plan;
mod record;

/// A line of what was done before the files were lowered, said once it is
/// known whether that stands.
enum Said {
    /// A file left as it is.
    Kept(String),
    /// What was done, or in a dry run would be.
    Did(String),
}

#[derive(Args)]
pub struct Migrate {
    /// The files to migrate, or directories for every `.qml` file below
    /// them.
    #[arg(required = true)]
    paths: Vec<PathBuf>,
    /// Write each lowered file in place. Without it nothing is changed and
    /// the command says what it would do.
    #[arg(long)]
    write: bool,
    /// The controls style the program starts with, which is what
    /// `import QtQuick.Controls` means: a file that imports it is lowered
    /// only where that is Basic, the style `Ljos.Controls.Basic` draws. Without
    /// it, the style a program started here would get
    /// (`QT_QUICK_CONTROLS_STYLE`, `QT_QUICK_CONTROLS_CONF`, the platform's).
    #[arg(long, value_name = "NAME")]
    style: Option<String>,
    /// The program's own types, as `ljos run --types` reads them: a file
    /// that imports a module of them is lowered against them. Without it,
    /// the `ljostypes.json` of the first path given (of a file, its
    /// directory), if it has one; the other paths are not looked in.
    #[arg(long, value_name = "FILE")]
    types: Option<PathBuf>,
    /// A catalogue of Qt's (`app_xx.ts`) whose translations are written as
    /// the `.po` catalogue `xx.po` beside it, each as the rewrite writes its
    /// call. A text files translate differently gets its file's name as its
    /// context; calls that would be one message with two translations keep
    /// their files.
    #[arg(long, value_name = "FILE")]
    catalogue: Option<PathBuf>,
    /// A directory of the program's import path, as the program is run
    /// with: a module whose `qmldir` is below it (`Parts` in
    /// `DIR/Parts/qmldir`) is one of the program's, read with the files
    /// that import it, not a module of Qt's. Given again for each
    /// directory, the first looked in first.
    #[arg(short = 'I', long = "import-path", value_name = "DIR")]
    import_path: Vec<PathBuf>,
    /// Every reason a kept file is kept, where without it only the first
    /// is said: each after it as `  and <file>:<line>:<column>: <why>`.
    #[arg(long)]
    all_reasons: bool,
    /// Also write a JSON report to FILE: each file lowered or kept, and of
    /// a kept one every reason, with its line, column and why, and apart
    /// from it the file kept that keeps this one (`cascade`).
    #[arg(long, value_name = "FILE")]
    json: Option<PathBuf>,
}

impl Migrate {
    /// The exit status.
    pub fn run(self) -> u8 {
        let (mut lowered, mut kept, mut failed) = (0, 0, false);
        // A run that was stopped is undone before anything is read: what it
        // left is no project of anyone's.
        let places = record::places(&self.paths);
        match record::recover(&places, self.write) {
            Ok(back) => back.iter().for_each(|line| eprintln!("{line}")),
            Err(why) => {
                why.iter().for_each(|line| eprintln!("{line}"));
                return 2;
            }
        }
        let catalogue = match self.catalogue.as_deref().map(catalogue::Catalogue::read) {
            None => None,
            Some(Ok(catalogue)) => Some(catalogue),
            Some(Err(e)) => {
                let path = self.catalogue.as_deref().unwrap_or(Path::new(""));
                eprintln!("{}: {e}", path.display());
                return 2;
            }
        };
        // The program's own types, where they are described: each project
        // is checked against them, and a file that imports a module of
        // them is lowered against them. Read before anything is renamed
        // or written, so a description that cannot be read leaves the
        // project as it was.
        let oracle = match self.oracle() {
            Ok(oracle) => oracle,
            Err(e) => {
                eprintln!("{e:#}");
                return 2;
            }
        };
        // Each file with the project it is of: the directory named, or the
        // directory of a file named, or the directory its module is
        // imported from (`root_of`), read as a lowered run reads it, so the
        // modules and directories a file imports are files to it. Roots
        // and keys are from absolute paths, so a file is the same file
        // however it is named.
        let mut files: Vec<(PathBuf, usize)> = Vec::new();
        let mut roots: Vec<PathBuf> = Vec::new();
        let at_of = |root: PathBuf, roots: &mut Vec<PathBuf>| {
            roots.iter().position(|r| *r == root).unwrap_or_else(|| {
                roots.push(root);
                roots.len() - 1
            })
        };
        // The `.ts` modules that use Ljós's syntax are renamed to `.lts`,
        // with the root of the project they are of.
        let mut modules: Vec<(PathBuf, usize)> = Vec::new();
        for path in &self.paths {
            if path.is_dir() {
                let at = at_of(root_of(&absolute(path)), &mut roots);
                let mut below = Vec::new();
                // A directory that cannot be read is said below.
                let _ = files_below(path, is_ts_module, &mut below);
                modules.extend(below.into_iter().map(|file| (file, at)));
            } else if is_ts_module(path) {
                let file = absolute(path);
                let dir = file.parent().unwrap_or(&file).to_owned();
                modules.push((path.clone(), at_of(root_of(&dir), &mut roots)));
                continue;
            }
            if path.is_dir() {
                let at = at_of(root_of(&absolute(path)), &mut roots);
                let mut below = Vec::new();
                if let Err(e) = files_below(path, is_qt_file, &mut below) {
                    eprintln!("{}: {e}", path.display());
                    failed = true;
                }
                files.extend(below.into_iter().map(|file| (file, at)));
            } else if is_qml(path) && !is_qt_file(path) {
                // A `.ljos` file is migrated already.
                continue;
            } else {
                let file = absolute(path);
                let dir = file.parent().unwrap_or(&file).to_owned();
                files.push((path.clone(), at_of(root_of(&dir), &mut roots)));
            }
        }
        let here = std::env::current_dir().ok().map(|dir| absolute(&dir));
        // Everything the run does to the project but `.ljos/`, so a write
        // that fails leaves none of it.
        let journal = std::sync::Arc::new(plan::Journal::default());
        if self.write {
            let journal = std::sync::Arc::clone(&journal);
            // DECISION: SIGHUP is not one of them, as `nohup` has a run go
            // on after it; a run it ends is undone by the next.
            crate::signals::before_end(move |signal| {
                // Held until the process has ended, so nothing more is done.
                std::mem::forget(journal.stop(signal));
            });
        }
        // A file whose `.ljos` name another has is left exactly as it is:
        // what would be renamed in it keeps its name.
        let left_as_is: plan::Taken = (files.iter())
            .filter_map(|(file, _)| Some((absolute(file), ljos_in_the_way(file)?)))
            .collect();
        let mut said = Vec::new();
        let mut renamed = false;
        // What failed once files were being written: nothing of the run is
        // left then, and what comes after is only looked at.
        let mut broke: Option<plan::Failed> = None;
        for (module, at) in &modules {
            let journal = self.write.then_some((&*journal, &places[..]));
            let here = here.as_deref();
            match rename_lts(&roots[*at], here, module, &left_as_is, journal, &mut said) {
                Ok(Some(did)) => renamed |= did,
                Ok(None) => failed = true,
                Err(failure) => {
                    broke = Some(failure);
                    break;
                }
            }
        }
        // A project with `.lts` modules, or about to have one, gets the
        // `tsconfig.json` stock TypeScript reads them with (`tsconfig-lts`).
        let lts = match crate::generated::find(None, &self.paths) {
            // Declarations whose modules are all gone are `ljos check`'s to
            // remove; the tsconfig.json is for a project with a module.
            Ok(found) => found
                .filter(|lts| !lts.modules.is_empty())
                .or_else(|| renamed.then(|| crate::generated::Lts::empty(&self.paths))),
            Err(e) => {
                eprintln!("{e:#}");
                failed = true;
                None
            }
        };
        if let Some(lts) = &lts
            && broke.is_none()
        {
            let journal = self.write.then_some((&*journal, &places[..]));
            match write_tsconfig(lts, journal) {
                Ok(lines) => said.extend(lines.into_iter().map(Said::Did)),
                Err(why) => broke = Some(why.into()),
            }
        }
        // Where the files a group may hold that were not named are looked
        // for: below each root of a file named, each read with that root's
        // project, as a module on its import path is a file to every file
        // below it.
        let named = roots.len();
        let mut unnamed: Vec<(PathBuf, usize)> = Vec::new();
        let mut seen = BTreeSet::new();
        for (at, root) in roots.iter().enumerate() {
            let mut below = Vec::new();
            // A file that cannot be read is said where it is named.
            let _ = files_below(root, is_qml, &mut below);
            for file in below {
                if seen.insert(absolute(&file)) {
                    unnamed.push((file, at));
                }
            }
        }
        // And below the directory the command runs in, where the files that
        // import a directory by its path are, unless a root already holds
        // it. Only a file whose imports name a named file's directory is
        // read, all with the one project of that directory.
        if let Some(here) = here.clone()
            && !roots.iter().any(|root| here.starts_with(root))
        {
            let mut below = Vec::new();
            let _ = files_below(&here, is_qml, &mut below);
            let importers = importers(
                &files,
                &here,
                below.into_iter().filter(|f| !seen.contains(&absolute(f))),
            );
            if !importers.is_empty() {
                let at = at_of(root_of(&here), &mut roots);
                unnamed.extend(importers.into_iter().map(|file| (file, at)));
            }
        }
        // A project loaded starts with the style a program started here
        // would get; `--style` chooses another.
        let chosen = self.style.clone().map(|name| ControlsStyle {
            name,
            fallback: None,
        });
        let import_path: Vec<PathBuf> = self.import_path.iter().map(|dir| absolute(dir)).collect();
        let mut around = Roots::new();
        for (at, root) in roots.iter().enumerate() {
            let oracle = || oracle.clone().unwrap_or_else(oracle_for_modules);
            // The root first, as a file beside the one that imports a
            // module is found before one of the import path.
            let beside: Vec<PathBuf> = import_path
                .iter()
                .filter(|dir| *dir != root)
                .cloned()
                .collect();
            let read: Vec<&Path> = std::iter::once(root.as_path())
                .chain(beside.iter().map(PathBuf::as_path))
                .collect();
            let project = match Project::load_roots(&read, oracle()) {
                Ok(mut project) => {
                    if chosen.is_some() {
                        project.set_controls_style(chosen.clone());
                    }
                    project
                }
                Err(e) => {
                    // A project only searched for importers is not the
                    // command's to fail on.
                    if at < named {
                        eprintln!("{}: {e}", root.display());
                        failed = true;
                    }
                    // A root that did not load is a project with nothing
                    // in it: its files have nothing beside them, and the
                    // style a loaded one would have.
                    let mut project = Project::new(oracle());
                    project.set_controls_style(chosen.clone().or_else(|| {
                        ljos_compiler::controls_style(
                            |name| std::env::var(name).ok(),
                            |path| std::fs::read_to_string(path).ok(),
                        )
                    }));
                    project
                }
            };
            around.push_with_import_path(root.clone(), beside, project);
        }
        // Every file first: files that name one another are lowered
        // together, as a lowered run lowers them (`qml_compat::Lowering`).
        let mut lowering = qml_compat::Lowering::to_ljos();
        let mut shown = BTreeMap::new();
        // Every file asked for has its entry, one that could not be read
        // too: the report's count of files is of them all.
        let mut report = Vec::new();
        for (file, at) in &files {
            let text = match std::fs::read_to_string(file) {
                Ok(text) => text,
                Err(e) => {
                    eprintln!("{}: {e}", file.display());
                    report.push(failed_json(file, &e));
                    failed = true;
                    continue;
                }
            };
            let key = around.place(file, *at);
            lowering.put(&key, text);
            shown.insert(key, file);
        }
        // Then the files found around them, and every file a file uses,
        // until no more are found. Each is read, never written: one the
        // pass would lower keeps its group, so a named file is not lowered
        // to match a file that stays Qt's.
        loop {
            lowering.lower(&around);
            let used: Vec<(PathBuf, usize)> = lowering
                .uses()
                .filter_map(|(user, used)| {
                    // Of the two a type may be read from, the one there.
                    let ljos = PathBuf::from(format!("{used}.ljos"));
                    let file = if ljos.exists() {
                        ljos
                    } else {
                        PathBuf::from(format!("{used}.qml"))
                    };
                    Some((file, around.root_of(user)?))
                })
                .filter(|(file, _)| lowering.written(&file_key(file)).is_none())
                .collect();
            unnamed.extend(used);
            let mut found = false;
            for (file, at) in std::mem::take(&mut unnamed) {
                if lowering.written(&file_key(&file)).is_some() {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&file) else {
                    continue;
                };
                let key = around.place(&file, at);
                // A `.ljos` file is migrated already: what it imports keeps
                // none of the files it uses.
                if file.extension().and_then(|e| e.to_str()) == Some("ljos") {
                    lowering.put_ljos(&key, text);
                } else {
                    lowering.put_read_only(&key, text);
                }
                found = true;
            }
            if !found {
                break;
            }
        }
        // The modules the lowered files import are written below, to the
        // disk, by rules of the command's own.
        let _ = lowering.settle(&around);
        // A file the pass lowers whose `.ljos` name another file has is
        // kept, and with it the files it uses: lowered and renamed, they
        // would be Ljós's API that the file left as Qt's reads.
        let taken: BTreeMap<&str, String> = (shown.iter())
            .filter_map(|(key, file)| Some((key.as_str(), ljos_in_the_way(file)?)))
            .collect();
        let mut any_in_the_way = false;
        for (key, to) in &taken {
            if matches!(lowering.lowering(key), Some(Outcome::Lowered(_))) {
                let to = to.clone();
                lowering.keep(key, qml_compat::Cause::InTheWay { to });
                any_in_the_way = true;
            }
        }
        if any_in_the_way {
            let _ = lowering.settle(&around);
        }
        // What each lowered file needs is tried before any is touched. One
        // that cannot be had is kept, and the files it uses and that use it
        // are lowered again beside it as Qt's, until every one can be. One
        // in Ljós's API already is left with its name, which none of the
        // others is lowered to match.
        let around_of: BTreeMap<&str, usize> = (shown.keys())
            .filter_map(|key| Some((key.as_str(), around.root_of(key)?)))
            .collect();
        let base = |key: &str| {
            let at = around_of.get(key).copied().unwrap_or_default();
            base_of(&roots[at], here.as_deref())
        };
        let mut refused: BTreeMap<&str, String> = BTreeMap::new();
        let (own, mut ready) = loop {
            if let Some(catalogue) = &catalogue {
                catalogue.translate(&mut lowering, &around, &shown);
            }
            let own = in_ljos_api(&lowering, &around, shown.keys());
            let left = |key: &str| taken.contains_key(key) || refused.contains_key(key);
            let planned = plan::planned(&lowering, &shown, &own, left, base);
            if self.write
                && broke.is_none()
                && (catalogue.is_some() || !planned.is_empty())
                && let Err(why) = journal.begin(&places)
            {
                broke = Some(why.into());
            }
            let write = (self.write && broke.is_none()).then_some(&*journal);
            let tried = plan::ready(&planned, &left_as_is, write);
            drop(planned);
            let cannot = match tried {
                Ok(ready) => break (own, ready),
                Err(cannot) => cannot,
            };
            failed = true;
            for (key, why) in cannot {
                eprintln!("{why}");
                if own.contains_key(key) {
                    refused.insert(key, why);
                } else {
                    lowering.keep(key, qml_compat::Cause::Unwritten { why });
                }
            }
            let _ = lowering.settle(&around);
        };
        let typed = findings_typed(&lowering, &mut around, shown.keys());
        let left = |key: &str| taken.contains_key(key) || refused.contains_key(key);
        let planned = plan::planned(&lowering, &shown, &own, left, base);
        // Why nothing is lowered, where what was tried failed after all.
        let mut undone = None;
        let done = if let Some(failure) = broke {
            Err(failure)
        } else if self.write {
            // A file nothing compiled typed is not known to keep the
            // checker's rules: it stays JavaScript.
            let typed = |key: &str| typed.get(key) == Some(&0);
            // Written before the files, from the files as they are lowered:
            // a file the catalogue cannot be written for is not written
            // either.
            let po = catalogue.as_ref().map(|catalogue| {
                let text = catalogue.po(&lowering, &shown);
                journal.stage(&catalogue.po_path(), &text, catalogue.po_text())
            });
            match po.transpose() {
                Ok(po) => journal.put(&planned, &mut ready, po, typed),
                Err(why) => Err(why.into()),
            }
        } else {
            Ok(())
        };
        // What was there is kept until now, and a pipe closed at the first
        // line on stdout ends the process.
        let done = done.and_then(|()| Ok(journal.done()?));
        match done {
            Ok(again) => {
                for line in &again {
                    eprintln!("{line}");
                    failed = true;
                }
                // DECISION: the base the fixed tsconfig.json extends is
                // written with it, as `ljos check` would write it, and not
                // said: it is a generated file, not one of the project's.
                // So it is not undone but written last.
                if self.write
                    && let Some(lts) = &lts
                    && let Err(e) = lts.write()
                {
                    eprintln!("{e:#}");
                    failed = true;
                }
            }
            Err(mut failure) => {
                failure.stuck.extend(journal.undo());
                for line in failure.told(self.write) {
                    eprintln!("{line}");
                }
                failed = true;
                undone = Some(failure.why);
            }
        }
        for line in &said {
            match line {
                Said::Did(_) if undone.is_some() => {}
                Said::Kept(line) | Said::Did(line) => outln!("{line}"),
            }
        }
        if let Some(catalogue) = &catalogue
            && undone.is_none()
        {
            let wrote = if self.write { "wrote" } else { "would write" };
            outln!("{wrote} {}", catalogue.po_path().display());
        }
        let mentions = Mentions::default();
        for (key, &file) in &shown {
            let (Some(outcome), Some(text)) = (lowering.lowering(key), lowering.written(key))
            else {
                continue;
            };
            match outcome {
                Outcome::Kept(why) if matches!(why.cause, qml_compat::Cause::InTheWay { .. }) => {
                    kept += 1;
                    failed = true;
                    outln!("kept {}: {}", file.display(), why.cause);
                    report.push(kept_json(file, text, why.at, &why.cause.to_string()));
                }
                // Said where it was tried: it is not one the pass keeps.
                Outcome::Kept(qml_compat::Kept {
                    cause: qml_compat::Cause::Unwritten { why },
                    ..
                }) => report.push(failed_json(file, why)),
                Outcome::Unchanged | Outcome::Kept(_) => {
                    let why = match outcome {
                        Outcome::Kept(why) => Some(why),
                        _ => None,
                    };
                    let imports = match (own.get(key), why) {
                        // Under a name where nothing in Ljós's API says
                        // otherwise, the pass's reason stands.
                        (Some(QtImports::Kept { .. }), Some(why))
                            if matches!(why.cause, qml_compat::Cause::Aliased(_)) =>
                        {
                            kept += 1;
                            self.kept_for(file, text, why, &lowering, &around, key, &mut report);
                            continue;
                        }
                        (Some(imports), _) => imports,
                        (None, Some(why)) => {
                            kept += 1;
                            self.kept_for(file, text, why, &lowering, &around, key, &mut report);
                            continue;
                        }
                        (None, None) => continue,
                    };
                    let stays = match imports {
                        QtImports::None | QtImports::Lowered { .. } => None,
                        QtImports::Kept { uri, ljos, at } => {
                            Some((*at, beside_ljos_api(uri, ljos)))
                        }
                        QtImports::Lacks {
                            uri,
                            ljos,
                            name,
                            at,
                            also,
                        } => Some((*at, lacks(uri, ljos, name, also))),
                        QtImports::Aliased { why, at }
                        | QtImports::FoundFirst { why, at }
                        | QtImports::NamedAsGlobal { why, at } => Some((*at, why.clone())),
                    };
                    if let Some((at, why)) = stays {
                        kept += 1;
                        let (line, column) = line_column(text, at);
                        outln!("kept {}:{line}:{column}: {why}", file.display());
                        report.push(kept_json(file, text, at, &why));
                        continue;
                    }
                    // A file the rename would put in Ljós's API whose
                    // `.ljos` name another file has is neither lowered nor
                    // renamed: written, it would be Ljós's API in a `.qml`
                    // file, which does not run.
                    if let Some(to) = taken.get(key.as_str()) {
                        kept += 1;
                        failed = true;
                        let why = format!("it would be renamed to {to}, but {to} is in the way");
                        outln!("kept {}: {why}", file.display());
                        // Said of no place in the file, as the line says it.
                        report.push(kept_json(file, text, 0, &why));
                        continue;
                    }
                    if let Some(why) = refused.get(key.as_str()).or(undone.as_ref()) {
                        report.push(failed_json(file, why));
                        continue;
                    }
                    if let QtImports::Lowered { edits, .. } = imports {
                        let did = if self.write { "lowered" } else { "would lower" };
                        outln!("{did} {} ({edits} edits)", file.display());
                        lowered += 1;
                        report.push(lowered_json(file, *edits));
                    }
                    // A file in Ljós's API is a `.ljos` one
                    // (docs/DIALECT.md §4.23): one written in it already is
                    // renamed.
                    let ready = ready.get(key.as_str());
                    if let Some(plan) = ready.and_then(|ready| ready.rename.as_ref()) {
                        say_renamed_ljos(plan, &base(key), file, self.write, &mentions);
                    }
                }
                Outcome::Lowered(done) => {
                    if let Some(why) = &undone {
                        report.push(failed_json(file, why));
                        continue;
                    }
                    let edits = done.changes.len();
                    lowered += 1;
                    report.push(lowered_json(file, edits));
                    let (did, wrote) = if self.write {
                        ("lowered", "wrote")
                    } else {
                        ("would lower", "would write")
                    };
                    outln!("{did} {} ({edits} edits)", file.display());
                    let ready = ready.get(key.as_str());
                    for module in ready.iter().flat_map(|ready| &ready.modules) {
                        outln!("{wrote} {}", module.display());
                    }
                    if let Some(findings @ 1..) = typed.get(key).copied() {
                        outln!(
                            "scripts of {} stay JavaScript: typed, ljos check finds {findings}",
                            file.display()
                        );
                    }
                    if let Some(plan) = ready.and_then(|ready| ready.rename.as_ref()) {
                        say_renamed_ljos(plan, &base(key), file, self.write, &mentions);
                    }
                }
            }
        }
        outln!("{} files, {lowered} lowered, {kept} kept", files.len());
        if let Some(path) = &self.json {
            let json = serde_json::json!({
                "files": files.len(),
                "lowered": lowered,
                "kept": kept,
                "report": report,
            });
            let written = serde_json::to_string_pretty(&json)
                .map_err(std::io::Error::other)
                .and_then(|text| std::fs::write(path, text + "\n"));
            if let Err(e) = written {
                eprintln!("{}: {e}", path.display());
                failed = true;
            }
        }
        if failed { 2 } else { 0 }
    }

    /// Says why the pass keeps `file`: its first reason, and with
    /// `--all-reasons` every other one after it; and notes them all for
    /// the JSON report.
    #[allow(clippy::too_many_arguments)]
    fn kept_for(
        &self,
        file: &Path,
        text: &str,
        why: &qml_compat::Kept,
        lowering: &qml_compat::Lowering,
        project: &dyn qml_compat::Project,
        key: &str,
        report: &mut Vec<serde_json::Value>,
    ) {
        let (line, column) = line_column(text, why.at);
        outln!("kept {}:{line}:{column}: {}", file.display(), why);
        if !self.all_reasons && self.json.is_none() {
            return;
        }
        let mut every = lowering.reasons(key, project);
        if every.is_empty() {
            every.push(why.clone());
        }
        if self.all_reasons {
            for other in every.iter().filter(|other| *other != why) {
                let (line, column) = line_column(text, other.at);
                outln!("  and {}:{line}:{column}: {other}", file.display());
            }
        }
        let reasons: Vec<serde_json::Value> = every
            .iter()
            .map(|kept| {
                let (line, column) = line_column(text, kept.at);
                match &kept.cause {
                    qml_compat::Cause::Group { with, cause } => serde_json::json!({
                        "line": line,
                        "column": column,
                        "reason": cause.to_string(),
                        "cascade": with,
                    }),
                    cause => serde_json::json!({
                        "line": line,
                        "column": column,
                        "reason": cause.to_string(),
                        "cascade": null,
                    }),
                }
            })
            .collect();
        report.push(serde_json::json!({
            "file": file.display().to_string(),
            "status": "kept",
            "reasons": reasons,
        }));
    }
}

/// A file kept for one reason, `why` at `at`, as the JSON report has it.
fn lowered_json(file: &Path, edits: usize) -> serde_json::Value {
    serde_json::json!({
        "file": file.display().to_string(),
        "status": "lowered",
        "edits": edits,
    })
}

fn failed_json(file: &Path, error: &dyn std::fmt::Display) -> serde_json::Value {
    serde_json::json!({
        "file": file.display().to_string(),
        "status": "failed",
        "error": error.to_string(),
    })
}

fn kept_json(file: &Path, text: &str, at: usize, why: &str) -> serde_json::Value {
    let (line, column) = line_column(text, at);
    serde_json::json!({
        "file": file.display().to_string(),
        "status": "kept",
        "reasons": [{"line": line, "column": column, "reason": why, "cascade": null}],
    })
}

/// Per lowered file of `keys`, what the checker finds in it typed, without
/// `pragma Scripts: JavaScript`, that it does not find in it with the
/// pragma: the findings of its scripts that typing it would add. Where that
/// is none the file is written typed, as it compiles to the same program
/// either way (the pragma only turns the checker's rules off).
///
/// Each file is compiled as it will be written: every lowered file is put in
/// its project first, as JavaScript, with the modules the pass writes beside
/// it, so a file is checked against the files and rows it will be read with.
/// A finding is told from another by its severity, code and message, not
/// where it is, as the pragma's line moves the lines below it.
fn findings_typed<O: TypeOracle>(
    lowering: &qml_compat::Lowering,
    around: &mut Roots<O>,
    keys: impl Iterator<Item = impl AsRef<str>>,
) -> BTreeMap<String, usize> {
    let lowered: Vec<(String, &str, &qml_compat::Lowered)> = keys
        .filter_map(|key| {
            let key = key.as_ref();
            match lowering.lowering(key)? {
                Outcome::Lowered(done) => Some((key.to_owned(), lowering.written(key)?, done)),
                _ => None,
            }
        })
        .collect();
    for (key, written, done) in &lowered {
        let Some((project, in_project)) = around.project_mut(key) else {
            continue;
        };
        let in_project = in_project.to_owned();
        for (name, text) in &done.modules {
            let path = match in_project.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{name}"),
                None => name.clone(),
            };
            project.add_script(&path, text.clone());
        }
        // It is written as a `.ljos` file, and only that name puts it in
        // Ljós's API (docs/DIALECT.md §4.23).
        project.add_ljos(
            &in_project,
            qml_compat::migrated(written, &done.text, false),
        );
    }
    let findings = |compiled: Result<ljos_compiler::Compiled, Vec<ljos_compiler::Diagnostic>>| {
        let mut found: BTreeMap<String, usize> = BTreeMap::new();
        let mut count = |d: &ljos_compiler::Diagnostic| {
            // A script the file imports is said once the file is typed,
            // whatever its own scripts are: it is no rule they break.
            if d.code == ljos_compiler::Code::JsScript {
                return;
            }
            *found
                .entry(format!("{:?} {} {}", d.severity, d.code, d.message))
                .or_default() += 1;
        };
        match &compiled {
            Ok(compiled) => compiled.all_diagnostics().for_each(|(_, d)| count(d)),
            Err(diagnostics) => diagnostics.iter().for_each(count),
        }
        found
    };
    lowered
        .iter()
        .filter_map(|(key, written, done)| {
            let (project, in_project) = around.project_mut(key)?;
            let in_project = in_project.to_owned();
            let javascript = findings(ljos_compiler::compile_file(project, &in_project));
            let typed = qml_compat::migrated(written, &done.text, true);
            let typed = findings(ljos_compiler::compile_text(project, &in_project, &typed));
            let more = typed
                .iter()
                .map(|(finding, n)| n.saturating_sub(javascript.get(finding).copied().unwrap_or(0)))
                .sum();
            Some((key.clone(), more))
        })
        .collect()
}

/// The files of `candidates` whose imports name the directory of a file of
/// `named`: by its path (`import "parts"`), or by the module its `qmldir`
/// or build says it is (`import Gauges`). The others are not read further, so a
/// tree around the files named costs a parse of each file, not a project.
fn importers(
    named: &[(PathBuf, usize)],
    here: &Path,
    candidates: impl Iterator<Item = PathBuf>,
) -> Vec<PathBuf> {
    let dirs: BTreeSet<PathBuf> = named
        .iter()
        .filter_map(|(file, _)| absolute(file).parent().map(Path::to_owned))
        .collect();
    // A module the file is of: one described in its directory, or one a
    // directory above it (up to `here`) describes with the file among its
    // types, as a build may list a file from a subdirectory.
    let mut modules = BTreeSet::new();
    // Named files share their directories and those above them: each is
    // read once.
    let mut described: BTreeMap<PathBuf, Vec<ljos_front::discover::Module>> = BTreeMap::new();
    for (file, _) in named {
        let file = absolute(file);
        let Some(own) = file.parent() else { continue };
        for dir in own.ancestors() {
            if dir != own && !dir.starts_with(here) {
                break;
            }
            let found = described
                .entry(dir.to_owned())
                .or_insert_with(|| ljos_compiler::described_in(dir));
            for module in found.iter() {
                let holds = dir == own
                    || module
                        .types
                        .iter()
                        .any(|ty| absolute(&dir.join(&ty.path)) == file);
                if holds {
                    modules.insert(module.uri.clone());
                }
            }
        }
    }
    candidates
        .filter(|file| {
            let Ok(text) = std::fs::read_to_string(file) else {
                return false;
            };
            let found = qml_compat::references(&text);
            let beside = absolute(file);
            let beside = beside.parent().unwrap_or(Path::new("/"));
            found
                .dirs
                .iter()
                .any(|dir| dirs.contains(&absolute(&beside.join(dir))))
                || found.modules.iter().any(|module| modules.contains(module))
        })
        .collect()
}

/// The project `dir`'s files are of: the directory a module in `dir` is
/// imported from, when its `qmldir` names one whose parts are the
/// directories it is in (`lib/Ui/Gauges` holding `module Ui.Gauges` is
/// imported from `lib`, with the files that import it), and `dir` itself
/// otherwise.
fn root_of(dir: &Path) -> PathBuf {
    let import_root = || {
        let text = std::fs::read_to_string(dir.join("qmldir")).ok()?;
        let uri = ljos_front::discover::qmldir(&text)?.uri;
        let mut root = dir;
        for part in uri.rsplit('.') {
            if root.file_name()? != part {
                return None;
            }
            root = root.parent()?;
        }
        Some(root)
    };
    import_root().unwrap_or(dir).to_owned()
}

impl Migrate {
    /// What the checker is told of the program's own types, where they
    /// are described: the file `--types` names, else the `ljostypes.json`
    /// of the first path given (of a file, its directory). The other paths
    /// are not looked in, so which description a file is lowered against
    /// does not depend on what the paths after the first hold.
    fn oracle(&self) -> anyhow::Result<Option<EngineOracle>> {
        let file = match self.types.as_deref() {
            Some(named) => crate::run::types_file(Some(named), Path::new(".")),
            None => self.paths.first().and_then(|path| {
                let dir = if path.is_dir() {
                    path.as_path()
                } else {
                    path.parent().unwrap_or(Path::new("."))
                };
                let dir = if dir.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    dir
                };
                // Named with its directory, as it was not named by the
                // person running the command.
                crate::run::types_file(None, dir)
                    .map(|(found, _)| (found.clone(), found.display().to_string()))
            }),
        };
        crate::run::read_types(file)?
            .map(|types| crate::run::oracle_for_types(&types))
            .transpose()
    }
}

/// Of the files `keys`, each in Ljós's API that the pass leaves as it is,
/// with what its imports of Qt's modules leave to do before it can be a
/// `.ljos` file. Such a file imports no Qt module Ljós's API takes the place
/// of (`ljos-qt-import`), so the rename never leaves an error behind.
fn in_ljos_api<'a, O: TypeOracle>(
    lowering: &qml_compat::Lowering,
    around: &Roots<O>,
    keys: impl Iterator<Item = &'a String>,
) -> BTreeMap<String, QtImports> {
    keys.filter_map(|key| {
        let (outcome, text) = (lowering.lowering(key)?, lowering.written(key)?);
        // The pass keeps a file for importing `Ljos.Ui` beside Qt's modules,
        // or one of them under a name; what is the person's to rewrite, if
        // anything, is the Qt import.
        let left = match outcome {
            Outcome::Unchanged => true,
            Outcome::Kept(why) => matches!(
                why.cause,
                qml_compat::Cause::ImportsWhatItLowersTo { .. } | qml_compat::Cause::Aliased(_)
            ),
            Outcome::Lowered(_) => false,
        };
        if !left || !ljos_compiler::rename::ljos_syntax(text) {
            return None;
        }
        let locals = qml_compat::Project::locals(around, key, lowering);
        let imports = ljos_compiler::rename::qt_imports(text, &*locals);
        Some((key.clone(), imports))
    })
    .collect()
}

/// Where what names a file of the project at `root` is looked for: below
/// the directory the command runs in, `here`, when `root` is in it, as a
/// file beside the directory named may name one of its files; else below
/// `root`.
fn base_of(root: &Path, here: Option<&Path>) -> PathBuf {
    here.filter(|here| root.starts_with(here))
        .unwrap_or(root)
        .to_owned()
}

/// Why a file in Ljós's API that imports `uri` stays `.qml`: its types
/// `ljos` names otherwise.
fn beside_ljos_api(uri: &str, ljos: &str) -> String {
    format!(
        "it imports `{uri}` beside Ljós's API, which a `.ljos` file does not: `{ljos}` takes its place, under names of its own; write what it names in Ljós's API, then migrate it"
    )
}

/// Why a file naming `name` keeps importing `uri`, whose module `ljos`
/// lacks it, or one of `also`'s: where none is described, which module
/// should have it is not known, so each is named.
fn lacks(uri: &str, ljos: &str, name: &str, also: &[(String, &'static str)]) -> String {
    let ljos = std::iter::once(ljos)
        .chain(also.iter().map(|(_, ljos)| *ljos))
        .collect::<Vec<_>>()
        .join(" or ");
    let uri = std::iter::once(uri)
        .chain(also.iter().map(|(uri, _)| uri.as_str()))
        .map(|uri| format!("`{uri}`"))
        .collect::<Vec<_>>()
        .join(" and ");
    format!("`{name}` is not in {ljos} yet, so the file keeps importing {uri}")
}

/// The 1-based line and column (in characters) of byte `at` of `text`.
fn line_column(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count() + 1)
}

/// A file of Qt's QML: a `.qml` one. A `.ljos` file is Ljós's already
/// (docs/DIALECT.md §4.23).
fn is_qt_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "qml")
}

/// A `.ts` module, not a declaration.
fn is_ts_module(path: &Path) -> bool {
    let name = path.to_string_lossy();
    name.ends_with(".ts") && !name.ends_with(".d.ts") && !catalogue::is_linguist(path)
}

/// Renames `module`, a `.ts` module of the project at `root`, to `.lts`
/// when it uses Ljós's syntax (`ts-lts-syntax`), and has each file that
/// imports it import the new name. Importers are looked for in [`base_of`]
/// `root`, and the output says which directory that is, as a file outside
/// it is not changed. The module
/// is renamed first, then its importers are written in the order of their
/// paths. It is done in `journal`, and without one only planned. Whether it
/// was renamed (or would be); None where it is said why not, and nothing
/// was touched: a file that cannot be read may import it, or one that does
/// is read-only or one of those `left`.
///
/// # Errors
/// A write failed. The files are as they were before this module, and the
/// rest of the run is to be undone.
///
/// DECISION: a module whose `.lts` name is taken is not renamed and is
/// said as kept, as `module-clash` and `ts-lts-syntax` say it in the
/// check; it is not counted with the QML files kept.
fn rename_lts(
    root: &Path,
    here: Option<&Path>,
    module: &Path,
    left: &plan::Taken,
    journal: Option<(&plan::Journal, &[PathBuf])>,
    said: &mut Vec<Said>,
) -> Result<Option<bool>, plan::Failed> {
    use ljos_compiler::rename::{LtsPlan, plan_lts};
    let Ok(text) = std::fs::read_to_string(module) else {
        eprintln!("{}: cannot be read", module.display());
        return Ok(None);
    };
    let base = &base_of(root, here);
    let plan = match plan_lts(base, module, &text) {
        Ok(LtsPlan::Rename(plan)) => plan,
        Ok(LtsPlan::NoSyntax | LtsPlan::Outside) => return Ok(Some(false)),
        Ok(LtsPlan::InTheWay { to }) => {
            said.push(Said::Kept(format!(
                "kept {}: it would be renamed to {to}, but {to} is in the way",
                module.display()
            )));
            return Ok(Some(false));
        }
        Err(e) => {
            eprintln!(
                "{e}; {} is not renamed, as what cannot be read may import it",
                module.display()
            );
            return Ok(None);
        }
    };
    let write = journal.is_some();
    if let Err(why) = plan::module_rewrites(&plan, module, left) {
        eprintln!("{why}");
        return Ok(None);
    }
    if let Some((journal, places)) = journal {
        journal.begin(places)?;
        journal.rename(&plan)?;
    }
    said.push(Said::Did(rename_line(
        &plan.into(),
        module,
        base,
        write,
        "the imports that name it",
    )));
    Ok(Some(true))
}

/// Has the project's `tsconfig.json` extend the generated base, in
/// `journal`, noted in the first of the directories beside it that takes a
/// file, or without one says what it would do: the lines to say.
///
/// # Errors
/// It cannot be read or written.
fn write_tsconfig(
    lts: &crate::generated::Lts,
    journal: Option<(&plan::Journal, &[PathBuf])>,
) -> Result<Vec<String>, String> {
    let path = lts.tsconfig();
    let Some((fix, read)) = lts.tsconfig_fix().map_err(|e| format!("{e:#}"))? else {
        return Ok(Vec::new());
    };
    let Some((journal, places)) = journal else {
        writable(&path).map_err(|e| plan::said(&path, &e))?;
        let would = fix.said.iter().map(|line| crate::generated::would(line));
        return Ok(would.collect());
    };
    journal.begin(places)?;
    journal.place(journal.stage(&path, &fix.text, read.as_deref())?)?;
    Ok(fix.said)
}

/// The name of `file`'s `.ljos` file where another file has it already
/// (`ljos_compiler::rename::LjosPlan::InTheWay`), looked at before
/// anything is written.
fn ljos_in_the_way(file: &Path) -> Option<String> {
    if file.extension().is_none_or(|e| e != "qml") {
        return None;
    }
    let target = file.with_extension("ljos");
    target.exists().then(|| {
        target
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    })
}

/// Says `plan`, `file`'s rename to `.ljos`, and which files name it that
/// the rename does not rewrite.
fn say_renamed_ljos(
    plan: &plan::Renamed,
    base: &Path,
    file: &Path,
    write: bool,
    mentions: &Mentions,
) {
    outln!("{}", rename_line(plan, file, base, write, "what names it"));
    said_mentions(base, file, &plan.to, mentions);
}

/// The files below a base that the rename does not rewrite, read once
/// for every rename under it: a rename changes none of them, so what one
/// rename read holds for the next.
#[derive(Default)]
struct Mentions {
    read: std::cell::RefCell<std::collections::HashMap<PathBuf, std::rc::Rc<Texts>>>,
}

/// Each file read, with its text.
type Texts = Vec<(PathBuf, String)>;

impl Mentions {
    fn below(&self, base: &Path) -> std::rc::Rc<Texts> {
        if let Some(files) = self.read.borrow().get(base) {
            return files.clone();
        }
        let mut below = Vec::new();
        // What cannot be listed was said already by the rename's own walk.
        let _ = files_below(base, not_rewritten, &mut below);
        let files: Vec<(PathBuf, String)> = below
            .into_iter()
            // A file too large to be a list of files is not read.
            .filter(|path| std::fs::metadata(path).is_ok_and(|m| m.len() <= 4 << 20))
            .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
            .collect();
        let files = std::rc::Rc::new(files);
        self.read
            .borrow_mut()
            .insert(base.to_owned(), files.clone());
        files
    }
}

/// Whether `text` names a file `name`: as a whole file name, not the end
/// of a longer one (`MyPanel.qml` does not name `Panel.qml`) nor the start
/// of one (`Panel.qml.bak`'s name is its own).
fn names_file(text: &str, name: &str) -> bool {
    let of_a_name = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.is_some_and(|c| of_a_name(c) || c == '.')
            && !after.is_some_and(|c| {
                of_a_name(c) || c == '.' && text[at + name.len() + 1..].starts_with(of_a_name)
            })
    })
}

/// Says which files below `base` that the rename does not rewrite name
/// `file` by its file name: a plugin's manifest, a build script, a list
/// of resources, a test. What they mean by it is theirs, so they are only
/// listed, for the person to name the `.ljos` file there.
fn said_mentions(base: &Path, file: &Path, to: &str, mentions: &Mentions) {
    let Some(name) = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return;
    };
    let shown: Vec<String> = mentions
        .below(base)
        .iter()
        .filter(|(_, text)| names_file(text, &name))
        .map(|(path, _)| match path.strip_prefix(base) {
            Ok(key) => key.display().to_string(),
            Err(_) => path.display().to_string(),
        })
        .collect();
    if !shown.is_empty() {
        outln!(
            "{} is named in {}, which are not rewritten: name {to} there",
            file.display(),
            shown.join(", ")
        );
    }
}

/// A file the rename of a `.qml` file does not rewrite: neither a
/// component file, a script, a module, a `qmldir` nor a `CMakeLists.txt`.
fn not_rewritten(path: &Path) -> bool {
    !path
        .file_name()
        .is_some_and(|name| name == "qmldir" || name == "CMakeLists.txt")
        && !path.extension().is_some_and(|e| {
            ["qml", "ljos", "js", "mjs", "ts", "lts"]
                .iter()
                .any(|x| e == *x)
        })
}

/// What is said of `plan`, the rename of `module` with what names it below
/// `base`, made when `write`: `renamed <file> to <name>, and <what> in
/// <files>; files outside <base> were not looked in`.
fn rename_line(
    plan: &plan::Renamed,
    module: &Path,
    base: &Path,
    write: bool,
    what: &str,
) -> String {
    let verb = if write { "renamed" } else { "would rename" };
    // Each importer, and where they were looked for, is shown as the
    // module is, from the directory the command was given, whatever
    // `base` was made absolute as.
    let written = module.display().to_string();
    let given = written.strip_suffix(plan.from.as_str());
    let shown: Vec<String> = plan
        .importers
        .iter()
        .map(|(key, path)| match given {
            Some(given) => format!("{given}{key}"),
            None => path.display().to_string(),
        })
        .collect();
    let looked = match given.map(|given| given.trim_end_matches('/')) {
        Some("") => ".".to_string(),
        Some(given) => given.to_string(),
        None => base.display().to_string(),
    };
    let importers = if shown.is_empty() {
        String::new()
    } else {
        format!(", and {what} in {}", shown.join(", "))
    };
    format!(
        "{verb} {} to {}{importers}; files outside {looked} were not looked in",
        module.display(),
        plan.to
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is named by its whole file name: the end of a longer name, or
    /// the start of one, is another file's.
    #[test]
    fn a_file_is_named_by_its_whole_name() {
        for text in [
            "Panel.qml",
            "qml/Panel.qml",
            "\"Panel.qml\",",
            "files: Panel.qml MyPanel.qml",
            "see Panel.qml.",
        ] {
            assert!(names_file(text, "Panel.qml"), "{text}");
        }
        for text in [
            "MyPanel.qml",
            "my-Panel.qml",
            "old.Panel.qml",
            "Panel.qml.bak",
            "Panel.qmlx",
            "Panel.qml_2",
        ] {
            assert!(!names_file(text, "Panel.qml"), "{text}");
        }
    }

    /// A name several undescribed imports may have is said to be missing
    /// from each of their modules, and the file to keep every one of them.
    #[test]
    fn a_name_several_imports_may_have_names_each_of_them() {
        assert_eq!(
            lacks("QtMultimedia", "Ljos.Media", "MediaRecorder", &[]),
            "`MediaRecorder` is not in Ljos.Media yet, so the file keeps importing `QtMultimedia`"
        );
        assert_eq!(
            lacks(
                "QtSensors",
                "Ljos.Sensors",
                "WebSocketServer",
                &[("QtWebSockets".to_owned(), "Ljos.Net")]
            ),
            "`WebSocketServer` is not in Ljos.Sensors or Ljos.Net yet, so the file keeps importing `QtSensors` and `QtWebSockets`"
        );
        assert_eq!(
            lacks(
                "QtSensors",
                "Ljos.Sensors",
                "Thing",
                &[
                    ("QtWebSockets".to_owned(), "Ljos.Net"),
                    ("QtMultimedia".to_owned(), "Ljos.Media"),
                ]
            ),
            "`Thing` is not in Ljos.Sensors or Ljos.Net or Ljos.Media yet, so the file keeps importing `QtSensors` and `QtWebSockets` and `QtMultimedia`"
        );
    }

    /// Below the directory the command runs in, only a file that imports a
    /// named file's directory is read: by its path or by its module.
    #[test]
    fn only_a_file_that_imports_a_named_directory_is_an_importer() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        at("lib/Gauges/qmldir", "module Gauges\nDial 1.0 Dial.qml\n");
        let dial = at("lib/Gauges/Dial.qml", "import QtQuick\nRectangle {}\n");
        let by_path = at(
            "a/Main.qml",
            "import QtQuick\nimport \"../lib/Gauges\"\nItem {}\n",
        );
        let by_module = at("b/Main.qml", "import QtQuick\nimport Gauges\nItem {}\n");
        let other = at("c/Main.qml", "import QtQuick\nimport \"parts\"\nItem {}\n");
        let found = importers(
            &[(dial, 0)],
            &absolute(dir.path()),
            [by_path.clone(), by_module.clone(), other].into_iter(),
        );
        assert_eq!(found, [by_path, by_module]);
    }
}
