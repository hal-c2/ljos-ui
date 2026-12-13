//! `ljos audit`: loads a `.ljos` or `.qml` file without a window, as `ljos render`
//! does, and runs the design audit (`ljos_audit`) on the scene it shows,
//! at each point of a matrix of settings.
//!
//! The report is grouped by rule, each finding at its `file:line`; with
//! `--json` it is the object `app_audit` gives. The exit status is 1 when
//! a finding is an error (certain), 0 otherwise: warnings and hints are
//! for a person to look at, not a gate.
//!
//! Given a directory or several files, each project (a directory, or the
//! directory of a file named) is loaded once, into one engine, and each
//! file is audited in turn: its report under `<file>:`, the path as it
//! was given (below a directory given, that directory's path joined with
//! the rest), then
//! `N file(s): E error(s), W warning(s), H hint(s)`. The status is 1 when
//! any file has an error.

use std::path::PathBuf;

use anyhow::{Context as _, bail};
use clap::Args;
use ljos_audit::{Matrix, Options, Severity};
use ljos_engine::{Engine, LjosType as _};

use crate::render;

#[derive(Args)]
pub struct Audit {
    /// The `.ljos` or `.qml` files to audit, or directories for every one
    /// below them. Every `.ljos` and `.qml` file in a file's directory and
    /// below is part of its project; a directory is a project, whose
    /// files are audited in one engine, each as the root of a scene.
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// A directory of the program's import path, as the program is run
    /// with: its modules and files are compiled with the project's. Given
    /// again for each directory, the first looked in first.
    #[arg(short = 'I', long = "import-path", value_name = "DIR")]
    import_path: Vec<PathBuf>,
    /// The program's own types, as `ljos run --types` reads them. Without
    /// it, each project's `ljostypes.json`, if it has one.
    #[arg(long, value_name = "FILE", conflicts_with = "example")]
    types: Option<PathBuf>,
    /// The settings to audit under: `current` (the scene as it opens),
    /// `full` (also light and dark at normal and high contrast, larger
    /// text and the small window), or points such as
    /// `"scheme=dark contrast=high; font-scale=2 size=640x480"`.
    #[arg(long, default_value = "full", value_parser = parse_matrix)]
    matrix: Matrix,
    /// Only these rules or areas, comma separated:
    /// `layout-offscreen,color`.
    #[arg(long, value_delimiter = ',')]
    rules: Vec<String>,
    /// Hold what can be pressed to the size a finger needs, not a pointer.
    #[arg(long)]
    touch: bool,
    /// The window's size in logical pixels. Without it, the root's own
    /// size, and 800x600 for a side it leaves at 0, as `ljos render`.
    #[arg(long, value_parser = render::parse_size, value_name = "WxH")]
    size: Option<(u32, u32)>,
    /// Read the roles of `Ljos.Design` from FILE instead of from the
    /// `theme.json` nearest the file, in its directory: the colours audited
    /// are the theme's.
    #[arg(long, value_name = "FILE")]
    theme: Option<PathBuf>,
    /// Milliseconds of application time to let pass before the audit.
    #[arg(long, default_value_t = 500, value_name = "MS")]
    settle: u64,
    /// At most this many findings.
    #[arg(long, value_name = "N")]
    max_findings: Option<usize>,
    /// Also run the checks that act: focus each stop, press Escape,
    /// toggle controls and open popups, which runs the file's own
    /// handlers. On by default, since the file runs in an engine and a
    /// home of the audit's own; `--act=false` when its handlers reach
    /// out (files, the network) and must not run.
    // DECISION: on here, unlike `app_audit` on a running application,
    // because nothing the handlers change outlives this run but what
    // they send or write outside it.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set, value_name = "BOOL")]
    act: bool,
    /// A gallery example id whose native backends to register, as for
    /// `ljos render --example`.
    #[arg(long, value_name = "ID")]
    example: Option<String>,
    /// The report as JSON on standard output.
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    fake_media: crate::fake_media::FakeMedia,
}

fn parse_matrix(text: &str) -> Result<Matrix, String> {
    text.parse().map_err(|e| format!("{e}"))
}

impl Audit {
    /// The exit status: 1 when an error was found.
    pub fn run(self) -> anyhow::Result<i32> {
        let mut options = if self.touch {
            Options::mobile()
        } else {
            Options::desktop()
        };
        options.matrix = self.matrix.clone();
        options.max_findings = self.max_findings;
        options.act = self.act;
        let options = options.only(&self.rules)?;

        // Each project with the files of it audited: a file named alone
        // is of its directory's project, and a directory is one project.
        let mut projects: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
        // Each file as the author named it, or as below the directory they
        // named: the engine is given the canonical path, the report this.
        let mut shown: std::collections::HashMap<PathBuf, PathBuf> =
            std::collections::HashMap::new();
        // A directory is said file by file even when it holds one.
        let mut a_directory = false;
        for given in &self.files {
            let path = given
                .canonicalize()
                .with_context(|| format!("{}", given.display()))?;
            if path.is_dir() {
                let mut below = Vec::new();
                crate::walk::files_below(&path, crate::walk::is_qml, &mut below)
                    .with_context(|| format!("{}", given.display()))?;
                if below.is_empty() {
                    bail!("{} holds no `.ljos` or `.qml` file", given.display());
                }
                for file in &below {
                    let as_given = file
                        .strip_prefix(&path)
                        .map_or_else(|_| file.clone(), |rest| given.join(rest));
                    shown.entry(file.clone()).or_insert(as_given);
                }
                projects.push((path, below));
                a_directory = true;
                continue;
            }
            shown.entry(path.clone()).or_insert_with(|| given.clone());
            let Some(dir) = path.parent() else {
                bail!("{} is in no directory", path.display());
            };
            match projects.iter_mut().find(|(d, _)| d == dir) {
                Some((_, files)) => files.push(path),
                None => projects.push((dir.to_owned(), vec![path])),
            }
        }
        // Read once, before any project: a file named that cannot be read
        // is said before anything is audited.
        let named = crate::run::read_types(
            self.types
                .as_deref()
                .and_then(|named| crate::run::types_file(Some(named), std::path::Path::new("."))),
        )?;
        let mut audited = Vec::new();
        for (dir, files) in &projects {
            let types = match &named {
                Some(named) => Some(named.clone()),
                None => crate::run::read_types(crate::run::types_file(None, dir))?,
            };
            audited.extend(self.project(dir, files, &options, types.as_ref())?);
        }
        // One file named alone is said as it always was; several, or a
        // directory's, each under its name, with what they found together
        // last.
        let shown = |file: &PathBuf| shown.get(file).unwrap_or(file).display().to_string();
        let errors: usize = audited
            .iter()
            .map(|(_, _, report)| report.count(Severity::Error))
            .sum();
        if let (false, [(_, dir, report)]) = (a_directory, audited.as_slice()) {
            if self.json {
                println!("{}", report.json());
            } else {
                say(report, dir);
            }
        } else if self.json {
            let files: Vec<serde_json::Value> = audited
                .iter()
                .map(|(file, _, report)| {
                    serde_json::json!({
                        "file": shown(file),
                        "report": report.json(),
                    })
                })
                .collect();
            println!("{}", serde_json::json!({ "files": files }));
        } else {
            for (file, dir, report) in &audited {
                println!("{}:", shown(file));
                say(report, dir);
            }
            let count = |severity| -> usize {
                audited
                    .iter()
                    .map(|(_, _, report)| report.count(severity))
                    .sum()
            };
            println!(
                "{} file(s): {} error(s), {} warning(s), {} hint(s)",
                audited.len(),
                count(Severity::Error),
                count(Severity::Warning),
                count(Severity::Hint),
            );
        }
        Ok(i32::from(errors > 0))
    }

    /// Audits each of `files`, of the project in `dir`, in one engine: the
    /// project is compiled once, and each file is made the root of a scene
    /// of its own, audited, and destroyed before the next is made.
    fn project(
        &self,
        dir: &std::path::Path,
        files: &[PathBuf],
        options: &Options,
        types: Option<&(ljos_engine::TypeDump, String)>,
    ) -> anyhow::Result<Vec<(PathBuf, PathBuf, ljos_audit::Report)>> {
        let engine = Engine::new();
        // The bundled font: the same layout, and so the same report, on
        // every machine.
        ljos::render::set_fonts(ljos::render::Fonts::Bundled);
        render::register_offscreen(&engine);
        self.fake_media.install(&engine);
        // `Settings` reads and writes the user's configuration: a home of
        // the run's own, so that what one audit's points wrote (a theme
        // that followed the scheme) is not what the next one starts from,
        // and the user's own settings are neither audited nor changed.
        // DECISION: the files of one project share it, as they share the
        // engine; a project's next file starts from what the last wrote.
        let home = Home::new()?;
        ljos_platform::Platform::of(&engine).set_env(home.env());
        render::register_example(&engine, self.example.as_deref());
        if let Some((dump, label)) = types {
            let standing = engine
                .register_stand_ins(dump)
                .map_err(|e| anyhow::anyhow!("{label}: {e}"))?;
            if !standing.types.is_empty() {
                crate::stderr::line(&format!(
                    "ljos: {label}: {} stand in: no Rust code provides them",
                    standing.types.join(", ")
                ));
            }
        }
        let oracle = match (&self.example, types) {
            (Some(_), _) => ljos::dev::EngineOracle::from_engine(&engine),
            (None, Some(types)) => crate::run::oracle_for_types(types)?,
            (None, None) => ljos::dev::EngineOracle::table_only(),
        };
        let keys = files
            .iter()
            .map(|file| {
                let key = file
                    .strip_prefix(dir)
                    .ok()
                    .and_then(|below| below.to_str())
                    .map(|below| {
                        let below = below.replace('\\', "/");
                        match below.rsplit_once('.') {
                            Some((stem, _)) => stem.to_owned(),
                            None => below,
                        }
                    });
                key.with_context(|| format!("{} has no file name", file.display()))
            })
            .collect::<anyhow::Result<Vec<String>>>()?;
        let source = render::load_with(dir, &self.import_path, &keys, oracle)?;
        // Before the roots are made, so nothing binds to the module's own
        // roles first.
        let theme = crate::run::read_theme(self.theme.as_deref(), &files[0], dir)?;
        ljos_design_qml::theme::apply(&engine, theme.as_ref())
            .map_err(crate::run::theme_refused)?;
        engine.set_component_source(source);
        render::stage_resources(&engine, dir);
        let mut audited = Vec::new();
        for (file, key) in files.iter().zip(&keys) {
            // A fresh record for each file, armed before its root is made
            // so that its startup turn is judged as any other: the engine
            // is shared, and a turn of one file's is not a later file's.
            engine.record_turns(false);
            ljos_audit::watch(&engine);
            ljos_controls::set_application_arguments(
                &engine,
                [crate::run::program(), file.display().to_string()],
            );
            let report = self.file(&engine, key, options)?;
            audited.push((file.clone(), dir.to_owned(), report));
        }
        // The engine writes what `Settings` holds as it goes, before the
        // home it writes in goes.
        drop(engine);
        ljos_platform::flush_writes();
        drop(home);
        Ok(audited)
    }

    /// The audit of the file `key`, made the root of a scene of its own in
    /// `engine`, which is destroyed once audited.
    fn file(
        &self,
        engine: &Engine,
        key: &str,
        options: &Options,
    ) -> anyhow::Result<ljos_audit::Report> {
        let (width, height) = self.size.unwrap_or(render::DEFAULT_SIZE);
        let picture = ljos::render::Picture::new(width, height).settle(self.settle);
        let picture = if self.size.is_none() {
            picture.root_sized()
        } else {
            picture
        };
        picture.install(engine);
        let root = engine
            .create_from_url(
                key,
                None,
                render::example_properties(self.example.as_deref()),
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        // `--size` is the platform window's, as a matrix point's size is:
        // a window root is resized to it, not measured against it at the
        // size it asked for.
        if let Some((w, h)) = self.size
            && engine
                .meta_of(root)
                .is_some_and(|m| m.inherits(ljos_controls::Window::static_meta()))
        {
            ljos_controls::WindowSystem::of(engine).resized(
                engine,
                root,
                [f64::from(w), f64::from(h)],
            );
        }
        // Where the scene had its items before the settle time passed:
        // what moved since is a layout shift.
        let mut before = None;
        let mut scene = picture
            .scene_seen(engine, root, |e, s| {
                before = Some(std::sync::Arc::new(ljos_audit::Placement::of(e, s)));
            })
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let options = Options {
            before,
            clock: picture.clock().into(),
            ..options.clone()
        };
        let report = ljos_audit::audit(engine, &mut scene, picture.now(), &options);
        drop(scene);
        engine.destroy_now(root);
        Ok(report)
    }
}

/// A report as `ljos audit` says it: by rule, then what it found at which
/// points.
fn say(report: &ljos_audit::Report, dir: &std::path::Path) {
    let base = format!("file://{}", dir.to_string_lossy());
    print!("{}", report.by_rule(&base));
    let points: Vec<String> = report.points.iter().map(ToString::to_string).collect();
    println!(
        "{} error(s), {} warning(s), {} hint(s) at {} point(s): {}",
        report.count(Severity::Error),
        report.count(Severity::Warning),
        report.count(Severity::Hint),
        points.len(),
        points.join("; ")
    );
}

/// A home directory for one run, under the temporary directory, removed
/// when the run ends.
struct Home(PathBuf);

impl Home {
    fn new() -> anyhow::Result<Home> {
        let dir = std::env::temp_dir().join(format!("ljos-audit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).with_context(|| format!("{}", dir.display()))?;
        Ok(Home(dir))
    }

    /// The process's environment with this home and no XDG directory of
    /// the user's.
    fn env(&self) -> ljos_platform::PathEnv {
        let mut env = ljos_platform::PathEnv::from_process();
        env.home = self.0.clone();
        env.vars
            .retain(|k, _| matches!(k.as_str(), "PATH" | "TMPDIR" | "XDG_RUNTIME_DIR"));
        env
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
