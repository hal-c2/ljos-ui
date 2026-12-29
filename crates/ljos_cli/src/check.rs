//! `ljos check`: compiles QML projects and says what the compiler says.
//! `--stats` adds the tier-1 coverage of their expressions: how many run in
//! the binding VM rather than in JavaScript, per file and in total, and why
//! the rest do not (ARCHITECTURE.md §5.4), and how many would be compiled
//! ahead of time if the files were shipped, with where each of the rest is
//! and why it runs dynamically.
//!
//! Each project is linted as well (`lint`, ARCHITECTURE.md §14) unless
//! `--no-lint` says not to: a finding has its rule's severity, and an
//! error fails the check unless `--lint=warn` says it is a warning.
//!
//! A property or a signal handler of a name its type does not have is
//! reported too (`members`), as a warning: the compiler leaves it to the
//! run. The types are Qt's and Ljós's own (`Ljos`, `QtTest`) alike.
//!
//! A `.po` catalogue in the project's `i18n` that lacks messages the
//! sources have is a warning too (`catalogues`): a run does not read the
//! sources to find that out.
//!
//! The program's own types are known as `ljos run` knows them: the file
//! `--types` names, else each project's `ljostypes.json`, found where
//! `ljos run` looks for it ([`crate::run::types_file`]).
//!
//! What the project's size tier lacks is an error (`ljos_compiler::tier`):
//! a type, a member, or an expression that needs the JavaScript engine.
//! The tier is the manifest's, or `--tier`'s ([`ljos::build::tier`]).
//!
//! `--reaches` checks nothing: it prints the modules a build of the
//! directory reaches from its root (`reaches`) and the dependencies of the
//! runtime they need (`needs`), for the bundle to build in, then the style
//! and the files beside the QML the build carries.

use std::{
    collections::HashMap,
    ffi::OsString,
    fmt::Write as _,
    path::{Path, PathBuf},
};

use anyhow::bail;
use clap::Args;
use ljos::{build::tier, dev::EngineOracle};
use ljos_compiler::{
    Severity, baseline, compile_project, compile_project_with, compile_roots_with, reach,
    tier::{Checker, Imported, NeedsEngine, Tier, import_at, kind_name},
    tier1::{Counts, Coverage, Fell, Tally},
};
use ljos_mcp_author::LjosFrontEnd;

use crate::stdout::{out, outln};

mod catalogues;
mod generated;
mod lint;
mod members;
mod port;
mod reaches;

#[derive(Args)]
pub struct Check {
    /// Project directories: every `.ljos` and `.qml` file below one is
    /// compiled as one project. Without one, this directory.
    #[arg(default_value = ".")]
    dirs: Vec<PathBuf>,
    /// Each directory is a tree of projects laid out as a set of examples
    /// is (`group/project/...`): every directory two below it is a project
    /// of its own.
    #[arg(long)]
    tree: bool,
    /// Report tier-1 coverage, and the reasons expressions are tier 2.
    #[arg(long)]
    stats: bool,
    /// With `--stats`: how many reasons to list.
    #[arg(long, default_value_t = 25)]
    top: usize,
    /// With `--stats`: leave the per-file table out.
    #[arg(long)]
    summary: bool,
    /// Do not print the compiler's warnings.
    #[arg(long)]
    quiet: bool,
    /// Leave the static lints out: what has no name for an assistive
    /// technology, and `qsTr` of what is not written out.
    #[arg(long)]
    no_lint: bool,
    /// What a lint error is: `error` fails the check; `warn` reports it as
    /// a warning, for a tree of code that is not yours.
    #[arg(long, value_enum, default_value_t = LintMode::Error, value_name = "MODE")]
    lint: LintMode,
    /// Give each file in Ljós's API to TypeScript as well, against the
    /// declarations `ljos types --dts` writes, and report its errors at
    /// their lines of the file: `deno check`, or the `tsc` `LJOS_TSC` names.
    /// Without either it says `SKIPPED: no tsc` and checks as it would.
    #[arg(long)]
    tsc: bool,
    /// Instead of compiling: report the Qt Quick types and members the
    /// projects use that Ljós lacks, by module, most used first.
    #[arg(long)]
    port: bool,
    /// The program's own types, as `ljos run --types` reads them: every
    /// project is checked against them. Without it, each project's own
    /// `ljostypes.json` (in the directory checked, or with `--tree` in each
    /// project's), if it has one; nowhere else is looked in. A file that is
    /// named or found and cannot be read stops the check.
    #[arg(long, value_name = "FILE", conflicts_with = "reaches")]
    types: Option<PathBuf>,
    /// The size tier to check for: what it lacks is an error. Without it,
    /// each project's own: `tier` under `[package.metadata.ljos]` in the
    /// nearest `Cargo.toml` from its directory up, else `app`, which has
    /// everything.
    #[arg(
        long,
        value_name = "TIER",
        value_parser = crate::tier::parser(),
        conflicts_with_all = ["reaches", "port"]
    )]
    tier: Option<Tier>,
    /// A directory of the program's import path, as the program is run
    /// with: the modules and files below it are the ones its files import,
    /// compiled with them, and not reported on themselves. Given again for
    /// each directory, the first looked in first.
    #[arg(
        short = 'I',
        long = "import-path",
        value_name = "DIR",
        conflicts_with = "reaches"
    )]
    import_path: Vec<PathBuf>,
    /// With `--port`: print JSON rather than text.
    #[arg(long, requires = "port")]
    json: bool,
    /// With `--port`: exit with an error if anything is missing. A type
    /// `ljostypes.json` describes is the program's own and never missing.
    #[arg(long, requires = "port")]
    deny_missing: bool,
    /// With `--port`: weigh against this API ledger's rows first (the tables
    /// of types answer where it has none). Without it the tables alone do.
    #[arg(long, requires = "port", value_name = "FILE")]
    ledger: Option<PathBuf>,
    /// With `--port`: list at most this many missing items per module.
    #[arg(long, requires = "port", value_name = "N")]
    limit: Option<usize>,
    /// The project's root, which `.ljos/` is written under: the
    /// declarations of its `.lts` modules and the base its `tsconfig.json`
    /// extends. Without it, the nearest directory up from the directories
    /// with a `tsconfig.json`, else the deepest one they share.
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// Instead of checking: print the modules a build of the one
    /// directory reaches from its root (`reaches QtQuick,
    /// QtQuick.Controls`), what `ljos bundle` builds in. Where it
    /// makes what only a GPU draws, a line names the first place (`needs
    /// the GPU: Main.ljos:4:5: View3D`): the processor alone can't draw it.
    #[arg(long, conflicts_with_all = ["tree", "stats", "port", "tsc"])]
    reaches: bool,
    /// With `--reaches`: the root component, a file of the directory
    /// without its extension.
    #[arg(
        long,
        requires = "reaches",
        default_value = "Main",
        value_name = "NAME"
    )]
    root: String,
    /// With `--reaches`: a file (`pages/*.qml`, `img/*.png`) the build
    /// keeps whatever reaches it, as `--keep` of the bundle; what it
    /// reaches counts too.
    #[arg(long, requires = "reaches", value_name = "PATTERN")]
    keep: Vec<String>,
    /// With `--reaches`: how the build shakes (`none`, `modules`, `types`,
    /// as the bundle's `--shake`; `types` when not given). After the
    /// modules it prints the style the QML was compiled for and the style
    /// files the build carries, or `carries every style` for `none`; the
    /// parts of the toolkit it links and what asked for each (`links
    /// controls::DESIGN for Ljos.Design.Motion`), none for `none`; then
    /// the files beside the QML it leaves out (`leaves out img/old.png`),
    /// or `carries every file` for `none`; last the components and
    /// exports it drops (`drops Main.qml Old, logic.lts cube`), or `keeps
    /// every component and export` for `none`.
    #[arg(long, requires = "reaches", value_parser = ["none", "modules", "types"], value_name = "HOW")]
    shake: Option<String>,
    /// With `--reaches`: a style (`Universal`) whose files the build
    /// carries whatever the QML was compiled for, as the bundle's
    /// `--keep-style`.
    #[arg(long = "keep-style", requires = "reaches", value_name = "STYLE")]
    keep_style: Vec<String>,
    /// With `--reaches`: a locale (`de`, `pt_BR`) whose catalogue in the
    /// directory's `i18n` the build carries, as the bundle's `--locale`;
    /// without one it carries every language's. A locale ships its
    /// language's catalogue too, and a language its locales'. It prints
    /// what it carries of each (`carries catalogues de (12 of 40
    /// messages)`) and the languages it leaves out.
    #[arg(long, requires = "reaches", value_name = "LOCALE")]
    locale: Vec<String>,
    /// With `--reaches`: a font (`fonts/icons.ttf`, `fonts/*.ttf`) the
    /// build cuts to the characters its QML and catalogues write out, as
    /// the bundle's `--subset-font`. It prints what it cuts (`subsets
    /// fonts/icons.ttf (14 of 2234 glyphs)`) and what it keeps whole and
    /// why.
    #[arg(long = "subset-font", requires = "reaches", value_name = "PATTERN")]
    subset_font: Vec<String>,
    /// With `--reaches`: write what the program would keep to FILE, as
    /// the `kept.json` the build writes beside its pack: what `ljos update
    /// --for` checks an update against. The QML is compiled for it
    /// against the toolkit's modules, as the build compiles it, and the
    /// program links the dependencies its QML needs and those `--with`
    /// names.
    #[arg(long, requires = "reaches", value_name = "FILE")]
    kept: Option<PathBuf>,
    /// With `--kept`: what else the program is built with, as the
    /// bundle's `--with` (comma-separated, may be given again). The
    /// dependencies among them (`network`, `regex`, `markdown`, …) are
    /// recorded as linked, so an update that needs one fits; `js` keeps
    /// the JS engine, as the bundle's `--js`, and so does `user-qml`
    /// (without either, or `--sources`, the program is recorded without
    /// the engine when nothing it carries needs it, as the bundle
    /// builds it, and refuses an update that needs it); the rest (opt-in
    /// modules) change nothing here.
    #[arg(long, requires = "kept", value_delimiter = ',', value_name = "PARTS")]
    with: Vec<String>,
    /// With `--kept`: the program carries its sources, as one that links
    /// the compiler so its users may change it does (the bundle's
    /// `--inspector`): it shakes nothing, and takes only an update that
    /// carries its sources too.
    #[arg(long, requires = "kept")]
    sources: bool,
    /// The program takes only updates signed with this key (`mise run
    /// bundle --update-key`): the `.pub` file `ljos update --new-key`
    /// wrote, or its 64 hex digits. `--kept` records it. The JS engine is
    /// then left out only when the compiler lowered every file of the
    /// directory's own, as an update can bring no Rust. What the program
    /// has of the toolkit keeps its Rust.
    #[arg(long, requires = "reaches", value_name = "KEY")]
    update_key: Option<String>,
}

/// How a lint that is certain counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum LintMode {
    Error,
    Warn,
}

/// What a run found.
#[derive(Default)]
pub struct Checked {
    pub files: usize,
    pub errors: usize,
    pub warnings: usize,
    /// One line per diagnostic.
    pub diagnostics: Vec<String>,
    pub coverage: Coverage,
    /// Whether the static lints are applied to each project as well.
    pub lint: bool,
    /// Whether a lint that is certain counts as a warning.
    pub lint_warn: bool,
    /// Whether each file's code ahead of time is generated, for `--stats`.
    pub ahead: bool,
    /// The size tier the next project is checked for.
    pub tier: Tier,
    /// The tiers projects were checked for that are not built yet.
    pub not_built: std::collections::BTreeSet<Tier>,
    /// Expressions compiled ahead of time, of all.
    pub compiled_ahead: usize,
    pub expressions: usize,
    /// One line per expression that would run dynamically.
    pub dynamic: Vec<String>,
    /// One line per expression or script a run without the JavaScript
    /// engine refuses, of the files the root reaches.
    pub needs_js: Vec<String>,
}

impl Check {
    /// The check `ljos check <words> <dir>` makes, for another command of
    /// this program.
    pub fn of(dir: &Path, words: &[String]) -> anyhow::Result<Self> {
        let command =
            <Self as Args>::augment_args(clap::Command::new("check").no_binary_name(true));
        let words = words.iter().map(OsString::from);
        let matches =
            command.try_get_matches_from(words.chain([OsString::from("--"), dir.into()]))?;
        Ok(<Self as clap::FromArgMatches>::from_arg_matches(&matches)?)
    }

    /// `--reaches`, each line of it to `say`.
    pub fn reach(&self, say: &mut dyn FnMut(String)) -> anyhow::Result<()> {
        reaches::report(self, say)
    }

    pub fn run(self) -> anyhow::Result<()> {
        if self.port {
            return port::run(&self);
        }
        if self.reaches {
            return self.reach(&mut |line| outln!("{line}"));
        }
        let mut checked = Checked {
            lint: !self.no_lint,
            lint_warn: self.lint == LintMode::Warn,
            ahead: self.stats,
            ..Checked::default()
        };
        // Read once, before any project: a file named that cannot be read
        // is said before anything else is.
        let named = self
            .types
            .as_deref()
            .map(|named| read_oracle(crate::run::types_file(Some(named), Path::new("."))))
            .transpose()?
            .flatten();
        for dir in &self.dirs {
            if !dir.is_dir() {
                bail!("{} is not a directory", dir.display());
            }
            if self.tree {
                for project in baseline::project_dirs(dir) {
                    let label = project.strip_prefix(dir).unwrap_or(&project);
                    let types = project_types(named.as_ref(), &project)?;
                    checked.set_tier(self.tier, &project);
                    checked.project(
                        &project,
                        &label.to_string_lossy(),
                        types,
                        &self.import_path,
                    )?;
                }
            } else {
                let types = project_types(named.as_ref(), dir)?;
                checked.set_tier(self.tier, dir);
                checked.project(dir, "", types, &self.import_path)?;
            }
        }
        // DECISION: each project of a tree has its own `.ljos/`, under the
        // directory the tree lays it out in, as it is checked on its own.
        if self.tree {
            for dir in &self.dirs {
                for project in baseline::project_dirs(dir) {
                    let only = std::slice::from_ref(&project);
                    generated::write(Some(&project), only, &self.dirs, &mut checked)?;
                }
            }
        } else {
            generated::write(
                self.project.as_deref(),
                &self.dirs,
                &self.dirs,
                &mut checked,
            )?;
        }
        for line in &checked.diagnostics {
            if !self.quiet || line.contains(": error: ") {
                eprintln!("{line}");
            }
        }
        // DECISION: said once a run, whatever is quiet: a check that finds
        // nothing must not read as a program that runs there.
        for note in checked.not_built.iter().filter_map(|tier| tier.note()) {
            eprintln!("note: {note}");
        }
        if self.tsc {
            checked.errors += self.typescript()?;
        }
        if self.stats {
            out!("{}", checked.stats(self.top, !self.summary));
        } else {
            outln!(
                "{} files, {} errors, {} warnings",
                checked.files,
                checked.errors,
                checked.warnings
            );
        }
        if checked.errors > 0 {
            bail!("{} errors", checked.errors);
        }
        Ok(())
    }
}

impl Check {
    /// What TypeScript says of the files in Ljós's API, at their lines; how
    /// many errors that is.
    fn typescript(&self) -> anyhow::Result<usize> {
        use ljos_compiler::ts::{self, Outcome};
        let mut errors = 0;
        for dir in &self.dirs {
            let projects = if self.tree {
                baseline::project_dirs(dir)
            } else {
                vec![dir.clone()]
            };
            for project in projects {
                let label = if self.tree {
                    project
                        .strip_prefix(dir)
                        .unwrap_or(&project)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    String::new()
                };
                match ts::check_dir(&project, None)? {
                    Outcome::Skipped => {
                        outln!("SKIPPED: no tsc");
                        return Ok(0);
                    }
                    Outcome::Checked { findings, .. } => {
                        for finding in findings {
                            let mut line = finding.to_string();
                            if !label.is_empty() {
                                line = format!("{label}/{line}");
                            }
                            eprintln!("{line}");
                            errors += 1;
                        }
                    }
                }
            }
        }
        Ok(errors)
    }
}

/// What the checker is told of the types described in `file`, as `ljos run`
/// tells its compiler.
fn read_oracle(file: Option<(PathBuf, String)>) -> anyhow::Result<Option<EngineOracle>> {
    crate::run::read_types(file)?
        .map(|types| crate::run::oracle_for_types(&types))
        .transpose()
}

/// The types the project in `dir` is checked against: those of the file
/// `--types` named, else of the project's own `ljostypes.json`.
fn project_types(named: Option<&EngineOracle>, dir: &Path) -> anyhow::Result<Option<EngineOracle>> {
    if let Some(named) = named {
        return Ok(Some(named.clone()));
    }
    // Named with its directory: a check reads many projects, and one of
    // them was not named by the person running it.
    let found = crate::run::types_file(None, dir).map(|(path, _)| {
        let label = path.display().to_string();
        (path, label)
    });
    read_oracle(found)
}

/// The authoring server's front end over the project in `dir`, told by name
/// of the types the program registers and of the import path's: Ljós's table
/// has neither.
fn front_end(dir: &Path, types: Option<&EngineOracle>, import_path: &[PathBuf]) -> LjosFrontEnd {
    LjosFrontEnd::new(dir)
        .with_types(
            types
                .into_iter()
                .flat_map(EngineOracle::named_types)
                .map(|(uri, name)| (uri.to_owned(), name.to_owned())),
        )
        .with_import_path(import_path.iter().cloned())
}

/// The name a report gives the file `key` of a project put under `label`.
fn shown_name(label: &str, key: &str) -> String {
    if label.is_empty() {
        key.to_owned()
    } else {
        format!("{label}/{key}")
    }
}

/// The paths of the project files `keys` in `dir`, and by each path the
/// name a report gives it.
fn project_files(
    dir: &Path,
    label: &str,
    keys: &[String],
) -> (Vec<PathBuf>, HashMap<String, String>) {
    let mut names = HashMap::new();
    let files = keys
        .iter()
        .map(|key| {
            let path = dir.join(key);
            names.insert(path.to_string_lossy().into_owned(), shown_name(label, key));
            path
        })
        .collect();
    (files, names)
}

impl Checked {
    /// Checks the project in `dir`, which is next, for the tier `named`, or
    /// else for its own. One whose manifest does not say has an error of its
    /// own, and is checked for all else: its findings and those of the
    /// projects after it do not wait on the manifest.
    pub fn set_tier(&mut self, named: Option<Tier>, dir: &Path) {
        self.tier = named
            .map_or_else(|| tier::of_project(dir), Ok)
            .unwrap_or_else(|why| {
                self.errors += 1;
                self.diagnostics.push(format!(
                    "{}: error: checked for the \"{}\" tier, as its own is not known: {why:#}",
                    dir.display(),
                    Tier::default()
                ));
                Tier::default()
            });
        if !self.tier.is_built() {
            self.not_built.insert(self.tier);
        }
    }

    /// Compiles the project in `dir`, against the program's own `types`
    /// where it has any, and adds it in. Its files are named under `label`.
    pub fn project(
        &mut self,
        dir: &Path,
        label: &str,
        types: Option<EngineOracle>,
        import_path: &[PathBuf],
    ) -> anyhow::Result<()> {
        let mut keys = Vec::new();
        let front = front_end(dir, types.as_ref(), import_path);
        // This project's lines, the stand-in notes among them, which no
        // finding is the same as.
        let start = self.diagnostics.len();
        // A module many files import is checked with each, and said once.
        let mut modules: std::collections::BTreeMap<String, Vec<ljos_compiler::Diagnostic>> =
            std::collections::BTreeMap::new();
        let (results, imported) = if import_path.is_empty() {
            let results = match types {
                Some(oracle) => compile_project_with(dir, oracle)?,
                None => compile_project(dir)?,
            };
            (results, Vec::new())
        } else {
            // The import path's files are compiled with the project's, as
            // the program reads them, and are the project's to check only
            // where they are below it.
            let roots: Vec<&Path> = std::iter::once(dir)
                .chain(import_path.iter().map(PathBuf::as_path))
                .collect();
            let all = match types {
                Some(oracle) => compile_roots_with(&roots, oracle)?,
                None => compile_roots_with(&roots, ljos_front::QtTypeOracle)?,
            };
            all.into_iter().partition(|file| {
                file.path
                    .as_deref()
                    .is_none_or(|path| path.starts_with(dir))
            })
        };
        // Each file's text as read once here, for the reach pass after:
        // none for a file that did not compile or is generated.
        let mut sources: Vec<Option<String>> = vec![None; results.len()];
        // What would need the JavaScript engine, by the file it is in, until
        // the reach pass says which files a run loads.
        let mut needs_js: Vec<(String, String, Vec<NeedsEngine>)> = Vec::new();
        for (file, kept) in results.iter().zip(&mut sources) {
            // A module's Controller is the module's, which is checked as
            // one of the project's files.
            if ljos_compiler::is_generated(&file.key) {
                continue;
            }
            if let Ok(compiled) = &file.result {
                for module in &compiled.modules {
                    modules
                        .entry(module.key.clone())
                        .or_insert_with(|| module.diagnostics.clone());
                }
            }
            self.files += 1;
            // A script that cannot be read is no member of the project's.
            if ljos_ir::files::is_component_file(&file.name()) {
                keys.push(file.name());
            }
            let name = shown_name(label, &file.name());
            let diagnostics = match &file.result {
                Ok(compiled) => {
                    // A row is the type, as it was before `.ljos`.
                    self.coverage
                        .add(&shown_name(label, &file.key), &compiled.file);
                    if self.ahead || !self.tier.has_scripts() {
                        let needs = self.compiled_ahead(&name, &compiled.file);
                        needs_js.push((file.name(), name.clone(), needs));
                    }
                    let source = std::fs::read_to_string(dir.join(file.name()));
                    for (uri, stood_in) in stood_in(&compiled.file.imports) {
                        let Some(types) = stood_in else {
                            let (line, column) = source
                                .as_deref()
                                .map_or((1, 1), |source| import_at(source, Imported::Module(uri)));
                            self.warnings += 1;
                            self.diagnostics.push(format!(
                                "{name}:{line}:{column}: warning: module \"{uri}\" is not \
                                 part of Ljós: its types stand in as empty Items, and what only \
                                 they have is left out [stand-in]"
                            ));
                            continue;
                        };
                        for ty in types {
                            let (line, column) = (ty.span.line, ty.span.column);
                            // Of several such modules none known to have it,
                            // naming one would be a guess.
                            let of = if ty.known {
                                format!(" of module \"{uri}\"")
                            } else {
                                String::new()
                            };
                            self.warnings += 1;
                            self.diagnostics.push(format!(
                                "{name}:{line}:{column}: warning: `{}`{of} is not part of \
                                 Ljós: it stands in as an empty Item, and what only it has is \
                                 left out [stand-in]",
                                ty.name
                            ));
                        }
                    }
                    *kept = source.ok();
                    &compiled.diagnostics
                }
                Err(diagnostics) => diagnostics,
            };
            // A file the parser gave up on has errors, whatever they are
            // marked as.
            if file.result.is_err() && diagnostics.is_empty() {
                self.errors += 1;
            }
            for diagnostic in diagnostics {
                if diagnostic.severity == Severity::Error || file.result.is_err() {
                    self.errors += 1;
                } else {
                    self.warnings += 1;
                }
                self.diagnostics
                    .push(format!("{name}:{diagnostic} [{}]", diagnostic.code));
            }
        }
        // A module name two files have is said on both, imported or not;
        // a project with no `.lts` module has none.
        let mut lts = Vec::new();
        crate::walk::files_below(
            dir,
            |path| path.extension().is_some_and(|e| e == "lts"),
            &mut lts,
        )?;
        if !lts.is_empty() {
            for module in ljos_compiler::module_clashes(dir)? {
                modules.insert(module.key, module.diagnostics);
            }
            // DECISION: every `.lts` module is checked, imported or not:
            // each has a declaration to write, which needs what is wrong
            // with it said.
            for module in ljos_compiler::lts_modules(dir)? {
                modules.entry(module.key).or_insert(module.diagnostics);
            }
        }
        // DECISION: a module counts as a file of the project, checked.
        for (key, diagnostics) in modules {
            self.files += 1;
            let name = shown_name(label, &key);
            for diagnostic in diagnostics {
                if diagnostic.severity == Severity::Error {
                    self.errors += 1;
                } else {
                    self.warnings += 1;
                }
                self.diagnostics
                    .push(format!("{name}:{diagnostic} [{}]", diagnostic.code));
            }
        }
        let reached = self.reach(label, &results, &sources);
        needs_js.retain(|(file, ..)| reached.as_ref().is_none_or(|r| r.contains(file)));
        self.outside_tier(
            label,
            &results,
            &sources,
            &imported,
            reached.as_ref(),
            &needs_js,
        );
        self.needs_js.extend(
            needs_js
                .iter()
                .flat_map(|(_, name, needs)| needs.iter().map(|need| needs_line(name, need))),
        );
        // What the compiler does not say and the run would: a name that is
        // no member of the type it is written on. Where the compiler said
        // it too, the finding, which may name what was meant, stands for
        // both, as an error when the compiler's was one.
        for finding in members::project(&front, dir, label, &keys)? {
            let said = self.diagnostics[start..]
                .iter()
                .position(|line| same_member(line, &finding));
            let Some(said) = said.map(|i| start + i) else {
                self.warnings += 1;
                self.diagnostics.push(finding);
                continue;
            };
            // Counted once already, as the compiler's.
            self.diagnostics[said] = if self.diagnostics[said].contains(": error: ") {
                finding.replacen(": warning: ", ": error: ", 1)
            } else {
                finding
            };
        }
        if self.lint {
            // After the compiler's own: a file that does not parse has no
            // lints.
            let linted = lint::project(&front, dir, label, &keys, self.tier, self.lint_warn)?;
            self.errors += linted.errors;
            self.warnings += linted.warnings;
            self.diagnostics.extend(linted.lines);
            // A catalogue behind the sources is a lint of the project's
            // text, not of a file of it.
            let behind = catalogues::project(dir, label);
            self.warnings += behind.len();
            self.diagnostics.extend(behind);
        }
        Ok(())
    }

    /// What a build that keeps only what `Main` reaches could not see, and
    /// the files nothing reaches (docs/research/14-tree-shaking.md §6.1).
    /// `sources` are the files' texts as [`Checked::project`] read them,
    /// one for each of `results`.
    ///
    /// Gives the files `Main` reaches, with their extensions: none where
    /// the project has no `Main` and every file is a root.
    fn reach(
        &mut self,
        label: &str,
        results: &[ljos_compiler::FileResult],
        sources: &[Option<String>],
    ) -> Option<std::collections::BTreeSet<String>> {
        let mut files = Vec::new();
        // DECISION: a project that does not compile says no file is
        // unreached: an edge from a file with errors may be missing.
        let mut failed = false;
        for (file, source) in results.iter().zip(sources) {
            match &file.result {
                Ok(compiled) => {
                    // A module the file imports may be what has the error.
                    failed |= compiled.has_errors();
                    files.push(reach::ReachFile {
                        key: &file.key,
                        compiled: &compiled.file,
                        source: source.as_deref(),
                    });
                }
                Err(_) => failed = true,
            }
        }
        // DECISION: a project without `Main` has every file as a root, as
        // a directory of tests does, and says none is unreached.
        let root = files
            .iter()
            .any(|file| file.key == "Main")
            .then_some("Main");
        let analysis = reach::analyse(&files, root, ljos_front::QtTypeOracle);
        for finding in analysis.findings {
            match finding.diagnostic.severity {
                Severity::Error => self.errors += 1,
                Severity::Warning => self.warnings += 1,
                Severity::Hint if failed => continue,
                // A hint counts as nothing: a project that is clean stays
                // clean.
                Severity::Hint => {}
            }
            self.diagnostics
                .push(finding.line(&shown_name(label, &finding.file)));
        }
        analysis
            .reach
            .root
            .is_some()
            .then_some(analysis.reach.files)
    }

    /// What the files a run loads use that the project's tier lacks.
    /// `needs_js` is what of them needs the JavaScript engine, by the file,
    /// and `imported` the import path's files, for what the project's are
    /// made of.
    ///
    /// DECISION: a file `Main` does not reach is not looked at, as it is no
    /// part of the program: it has its finding as unreached already. Of the
    /// import path's those that nothing is known to use are left out too.
    fn outside_tier(
        &mut self,
        label: &str,
        results: &[ljos_compiler::FileResult],
        sources: &[Option<String>],
        imported: &[ljos_compiler::FileResult],
        reached: Option<&std::collections::BTreeSet<String>>,
        needs_js: &[(String, String, Vec<NeedsEngine>)],
    ) {
        let is_reached = |file: &ljos_compiler::FileResult| {
            reached.is_none_or(|reached| reached.contains(&file.name()))
        };
        let texts: Vec<Option<String>> = imported
            .iter()
            .map(|file| std::fs::read_to_string(file.path.as_deref()?).ok())
            .collect();
        let own = results
            .iter()
            .zip(sources)
            .filter(|(file, _)| is_reached(file));
        let mut files: Vec<reach::ReachFile> = own
            .chain(imported.iter().zip(&texts))
            .filter_map(|(file, source)| {
                Some(reach::ReachFile {
                    key: &file.key,
                    compiled: &file.result.as_ref().ok()?.file,
                    source: source.as_deref(),
                })
            })
            .collect();
        // An edge from a file with errors may be missing.
        let is_whole = results
            .iter()
            .chain(imported)
            .all(|file| file.result.as_ref().is_ok_and(|file| !file.has_errors()));
        if reached.is_some() && !imported.is_empty() && is_whole {
            let program = reach::analyse(&files, Some("Main"), ljos_front::QtTypeOracle).reach;
            files.retain(|file| !program.unreached.contains(&file.name()));
        }
        let checker = Checker::new(self.tier, &files);
        for file in results {
            let Ok(compiled) = &file.result else {
                continue;
            };
            let name = file.name();
            if ljos_compiler::is_generated(&file.key) || !is_reached(file) {
                continue;
            }
            let scripts = needs_js
                .iter()
                .find(|(of, ..)| *of == name)
                .map_or(&[][..], |(_, _, needs)| needs);
            let shown = shown_name(label, &name);
            for diagnostic in checker.file(&file.key, &compiled.reads, scripts) {
                self.errors += 1;
                self.diagnostics
                    .push(format!("{shown}:{diagnostic} [{}]", diagnostic.code));
            }
        }
    }

    /// Counts what of `file` is compiled ahead of time, and gives what of
    /// it a run without the JavaScript engine refuses.
    fn compiled_ahead(&mut self, name: &str, file: &ljos_ir::CompiledFile) -> Vec<NeedsEngine> {
        let generated = tier::generate(file);
        self.expressions += generated.outcomes.len();
        self.compiled_ahead += generated.compiled();
        for (outcome, expr) in generated.outcomes.iter().zip(&file.exprs) {
            if let ljos_aot::Outcome::Refused(why) = outcome {
                self.dynamic.push(format!(
                    "{name}:{}:{}: runs dynamically: {why}",
                    expr.span.line, expr.span.column
                ));
            }
        }
        tier::needs_engine(file, &tier::without_engine(file, generated))
    }

    /// The coverage report.
    pub fn stats(&self, top: usize, per_file: bool) -> String {
        let mut out = String::new();
        let coverage = &self.coverage;
        let width = coverage
            .files
            .iter()
            .map(|(name, _)| name.chars().count())
            .max()
            .unwrap_or(0)
            .max("total".len());
        let row = |out: &mut String, name: &str, counts: &Counts| {
            let cell = |t: Tally| format!("{}/{}", t.tier1, t.total);
            let all = counts.all();
            let _ = writeln!(
                out,
                "{name:<width$}  {:>11}  {:>11}  {:>11}  {:>11}  {:>6.1}%",
                cell(counts.bindings),
                cell(counts.handlers),
                cell(counts.functions),
                cell(all),
                all.percent(),
            );
        };
        let _ = writeln!(
            out,
            "{:<width$}  {:>11}  {:>11}  {:>11}  {:>11}  {:>7}",
            "tier 1 / all", "bindings", "handlers", "functions", "all", "tier 1"
        );
        if per_file {
            for (name, counts) in &coverage.files {
                row(&mut out, name, counts);
            }
        }
        row(&mut out, "total", &coverage.total);
        let total = &coverage.total;
        let _ = writeln!(out);
        let _ = writeln!(out, "files      {}", coverage.files.len());
        for (what, tally) in [
            ("bindings ", total.bindings),
            ("handlers ", total.handlers),
            ("functions", total.functions),
            ("all      ", total.all()),
        ] {
            let _ = writeln!(
                out,
                "{what}  {} of {} tier 1 ({:.1}%)",
                tally.tier1,
                tally.total,
                tally.percent()
            );
        }
        let _ = writeln!(
            out,
            "compiled ahead of time  {} of {} ({:.1}%)",
            self.compiled_ahead,
            self.expressions,
            100.0 * self.compiled_ahead as f64 / self.expressions.max(1) as f64
        );
        let kinds = coverage.reasons_by_kind();
        if !kinds.is_empty() {
            self.reasons(&mut out, top, &kinds);
        }
        // Where each expression is: of a file, as the per-file table is.
        if per_file && !self.dynamic.is_empty() {
            let _ = writeln!(out);
            for line in &self.dynamic {
                let _ = writeln!(out, "{line}");
            }
        }
        // What a run without the JavaScript engine refuses, each at its
        // place: the list a build for a device works down. A summary keeps
        // only the count, as it keeps only the totals.
        let _ = writeln!(out);
        if per_file {
            for line in &self.needs_js {
                let _ = writeln!(out, "{line}");
            }
        }
        let _ = writeln!(out, "needs the JavaScript engine  {}", self.needs_js.len());
        out
    }

    fn reasons(&self, out: &mut String, top: usize, kinds: &[(&str, Fell)]) {
        let coverage = &self.coverage;
        // Bindings are what re-run when a property changes: the columns
        // say which reasons cost there and which only in a handler.
        let table =
            |out: &mut String, title: &str, rows: &mut dyn Iterator<Item = (&str, Fell)>| {
                let _ = writeln!(out);
                let _ = writeln!(out, "{title}");
                let _ = writeln!(
                    out,
                    "{:>7}  {:>8}  {:>8}  {:>9}",
                    "all", "bindings", "handlers", "functions"
                );
                for (reason, fell) in rows.take(top) {
                    let _ = writeln!(
                        out,
                        "{:>7}  {:>8}  {:>8}  {:>9}  {reason}",
                        fell.all(),
                        fell.bindings,
                        fell.handlers,
                        fell.functions
                    );
                }
            };
        table(
            out,
            "tier 2, by construct",
            &mut kinds.iter().map(|(kind, fell)| (*kind, *fell)),
        );
        let details = coverage.details_by_kind();
        table(
            out,
            "tier 2, in full",
            &mut details
                .iter()
                .map(|(reason, fell)| (reason.as_str(), *fell)),
        );
    }
}

/// How `--stats` says that something of the file `name` needs the
/// JavaScript engine.
fn needs_line(name: &str, need: &NeedsEngine) -> String {
    match need {
        NeedsEngine::Expression {
            kind,
            span,
            tier1,
            ahead,
        } => format!(
            "{name}:{}:{}: needs the JavaScript engine: {}: tier 1: {tier1}; ahead of time: \
             {ahead}",
            span.line,
            span.column,
            kind_name(*kind)
        ),
        NeedsEngine::Script { path } => {
            format!("{name}: needs the JavaScript engine: script \"{path}\"")
        }
    }
}

/// Whether the compiler's `line` and the finding `finding` are about one
/// name that is not there: both say so of one place, where a file writes one
/// path. Each has words of its own, so those are not compared.
fn same_member(line: &str, finding: &str) -> bool {
    let place = |l: &str| {
        l.find(": warning: ")
            .or_else(|| l.find(": error: "))
            .map(|at| l[..at].to_owned())
    };
    let is_of_a_member = members::CODES
        .iter()
        .any(|code| line.ends_with(&format!(" [{code}]")));
    is_of_a_member && place(line).is_some_and(|at| place(finding) == Some(at))
}

/// The modules among `imports` whose types stand in as empty Items, with
/// the types that do of one the runtime builds part of
/// ([`ljos_ir::Import::stood_in`]). The check says so where the compiler
/// does not: the run says it once, in its log, and a file that checks
/// clean would otherwise hide what it loses.
fn stood_in(
    imports: &[ljos_ir::Import],
) -> impl Iterator<Item = (&str, Option<&[ljos_ir::StoodIn]>)> {
    imports
        .iter()
        .filter(|import| import.stands_in)
        .filter_map(|import| match &import.source {
            ljos_ir::ImportSource::Module(uri) => Some((uri.as_str(), import.stood_in.as_deref())),
            ljos_ir::ImportSource::Path(_) => None,
        })
}
