//! `ljos test`: runs the `TestCase`s of `tst_*.ljos` and `tst_*.qml` files
//! and prints what Qt's runner for QML tests prints, and the tests of `*.test.ts` files
//! (Ljos.Test, docs/adr/0005-ljos-test.md), which it reports as TAP.
//!
//! The runner itself is `ljos_test::qttest`, which is given compiled files
//! and links no parser. This is the part that has one: it finds the test
//! files, compiles them with everything beside them and in the directories
//! named with `-import`, and gives each test file an engine of its own, so
//! that what one file leaves behind cannot change the next one's results.
//!
//! The report goes to standard output as it happens; what a file says
//! while it is being loaded, and what does not compile in a file that is
//! not a test, go to standard error. The exit status is the number of
//! failed tests, of both kinds.

mod script;

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    path::{Component, Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use anyhow::Context as _;
use clap::Args;
use ljos_compiler::{Compiled, Diagnostic, Project, Severity, compile_file, compile_text};
use ljos_engine::{
    ComponentSource, ComponentText, ComponentTextCompiler, ComponentTextError, Engine,
};
use ljos_ir::{CompiledFile, ImportSource};
use ljos_test::qttest::{Filter, Options, Session};
use ljos_test::script::{SUFFIX, Tap, TestHost, TestResult};
// `TestCase` and `SignalSpy` are in the table of types every file is read
// against (`qt_types`), as Qt's own are.
use ljos_front::QtTypeOracle;

use crate::stdout::outln;

/// What a test file's name starts with.
const TEST_PREFIX: &str = "tst_";

/// An import directory is not read deeper than this, so one that is not a
/// directory of modules (a home directory) cannot stall a run.
const MAX_IMPORT_DIRS: usize = 20_000;

#[derive(Args)]
pub struct Test {
    /// Test files (`tst_*.ljos`, `tst_*.qml`, `*.test.ts`), or directories
    /// searched for them. The current directory when none is given.
    paths: Vec<PathBuf>,
    /// A directory of modules only the tests import. May be given more
    /// than once; `-import`, as Qt's runner spells it, is read too.
    #[arg(long = "import", value_name = "DIR")]
    imports: Vec<PathBuf>,
    /// Run only what is named: `Case::function`, `Case::function:tag`, a
    /// test case or a function; of a `*.test.ts`, what its full name
    /// (`file > describe > test`) contains. May be given more than once.
    #[arg(long, value_name = "NAME")]
    filter: Vec<String>,
    /// Also write the results to this file, as JSON.
    #[arg(long, value_name = "FILE")]
    json: Option<PathBuf>,
    /// Also write the results of the `*.test.ts` files to this file, as
    /// JUnit XML.
    #[arg(long, value_name = "FILE")]
    junit: Option<PathBuf>,
    /// Keep the picture every `toMatchPicture` takes as its reference in
    /// `__pictures__/`, rather than compare it.
    #[arg(long)]
    update_pictures: bool,
    #[command(flatten)]
    fake_media: crate::fake_media::FakeMedia,
}

/// The `*.test.ts` results of the run so far, reported as they come.
struct Scripts {
    tap: Tap,
    results: Vec<TestResult>,
    options: ljos_test::script::Options,
}

impl Scripts {
    fn report(&mut self, result: &TestResult) {
        if self.results.is_empty() {
            outln!("{}", self.tap.header());
        }
        for line in self.tap.result(result) {
            outln!("{line}");
        }
        self.results.push(result.clone());
    }
}

/// The command line with Qt's spelling of the options turned into ours:
/// a test suite is run by the same script on both runners, and clap reads
/// `-import` as seven one-letter options.
pub fn arguments(args: impl Iterator<Item = OsString>) -> Vec<OsString> {
    let args: Vec<OsString> = args.collect();
    if args.get(1).is_none_or(|command| command != "test") {
        return args;
    }
    args.into_iter()
        .map(|arg| {
            if arg == "-import" {
                "--import".into()
            } else {
                arg
            }
        })
        .collect()
}

/// The files of one directory to run: all its test files, or the ones
/// named.
struct Suite {
    root: PathBuf,
    /// Keys of the files asked for by name; every test file when `None`.
    named: Option<Vec<String>>,
}

impl Test {
    /// Runs the tests and says how many failed, as an exit status.
    pub fn run(self) -> anyhow::Result<u8> {
        let imports = self
            .imports
            .iter()
            .map(|dir| {
                dir.canonicalize()
                    .with_context(|| format!("{}", dir.display()))
            })
            .collect::<anyhow::Result<Vec<PathBuf>>>()?;
        let suites = self.suites()?;
        let options = Options {
            filters: self.filter.iter().map(|f| Filter::parse(f)).collect(),
            // `grabImage(..).save("x.png")` writes beside where the run
            // was started, as with Qt's runner.
            save_dir: std::env::current_dir().context("the current directory")?,
            ..Options::default()
        };
        let mut session = Session::new(
            options,
            Box::new(|line| outln!("{line}")),
            Box::new(|line| eprintln!("{line}")),
        );
        let mut scripts = Scripts {
            tap: Tap::new(),
            results: Vec::new(),
            options: ljos_test::script::Options {
                filters: self.filter.clone(),
                update_pictures: self.update_pictures,
                ..ljos_test::script::Options::default()
            },
        };
        let mut found = 0;
        for suite in &suites {
            found += suite.run(&mut session, &mut scripts, &imports, self.fake_media)?;
        }
        if found == 0 {
            anyhow::bail!("no {TEST_PREFIX}*.qml, {TEST_PREFIX}*.ljos or *{SUFFIX} file to run");
        }
        let report = session.finish();
        if !scripts.results.is_empty() {
            for line in scripts.tap.footer() {
                outln!("{line}");
            }
        }
        if let Some(path) = &self.json {
            let json = if report.tests.is_empty() {
                ljos_test::script::to_json(&scripts.results)
            } else if scripts.results.is_empty() {
                report.to_json()
            } else {
                merged(
                    report.to_json(),
                    ljos_test::script::to_json(&scripts.results),
                )
            };
            let mut text =
                serde_json::to_string_pretty(&json).context("writing the report as JSON")?;
            text.push('\n');
            std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        }
        if let Some(path) = &self.junit {
            std::fs::write(path, ljos_test::script::junit(&scripts.results))
                .with_context(|| format!("writing {}", path.display()))?;
        }
        let failed = usize::from(report.exit_code()) + scripts.tap.failed();
        Ok(u8::try_from(failed.min(100)).unwrap_or(100))
    }

    /// What was asked for, by directory, in the order asked.
    fn suites(&self) -> anyhow::Result<Vec<Suite>> {
        let here = [PathBuf::from(".")];
        let paths = if self.paths.is_empty() {
            &here[..]
        } else {
            &self.paths[..]
        };
        let mut suites: Vec<Suite> = Vec::new();
        for path in paths {
            let path = path
                .canonicalize()
                .with_context(|| format!("{}", path.display()))?;
            if path.is_dir() {
                suites.push(Suite {
                    root: path,
                    named: None,
                });
                continue;
            }
            let root = path
                .parent()
                .with_context(|| format!("{} is in no directory", path.display()))?
                .to_owned();
            let key = key(&root, &path);
            // Files of one directory are one project, compiled once.
            match suites.last_mut() {
                Some(Suite {
                    root: last,
                    named: Some(keys),
                }) if *last == root => keys.push(key),
                _ => suites.push(Suite {
                    root,
                    named: Some(vec![key]),
                }),
            }
        }
        Ok(suites)
    }
}

impl Suite {
    /// Compiles the directory and runs its test files. Says how many
    /// there were.
    fn run(
        &self,
        session: &mut Session,
        scripts: &mut Scripts,
        imports: &[PathBuf],
        fake_media: crate::fake_media::FakeMedia,
    ) -> anyhow::Result<usize> {
        let root = &self.root;
        let project = project(root, imports)?;
        let typescript: Vec<String> = match &self.named {
            Some(keys) => keys
                .iter()
                .filter(|k| k.ends_with(SUFFIX))
                .cloned()
                .collect(),
            None => script::discover(root),
        };
        let tests: Vec<String> = match &self.named {
            Some(keys) => keys
                .iter()
                .filter(|k| !k.ends_with(SUFFIX))
                .cloned()
                .collect(),
            None => project
                .files()
                .filter(|key| name(key).starts_with(TEST_PREFIX))
                // An import directory is not searched for tests.
                .filter(|key| !key.starts_with("../"))
                .map(str::to_owned)
                .collect(),
        };

        let mut files = HashMap::new();
        let mut broken: BTreeMap<String, Broken> = BTreeMap::new();
        // What each test file imports, also of one that has a mistake: a
        // module that is not there is the first thing wrong with it.
        let mut modules: HashMap<String, Vec<String>> = HashMap::new();
        let keys: Vec<String> = project.files().map(str::to_owned).collect();
        for key in keys {
            let result = compile_file(&project, &key);
            if let Ok(compiled) = &result
                && tests.contains(&key)
            {
                modules.insert(key.clone(), runtime_modules(&compiled.file));
            }
            match compiled(result) {
                Ok(file) => {
                    files.insert(key, Arc::new(file));
                }
                Err(first) => {
                    broken.insert(key, first);
                }
            }
        }
        let source = Files(Rc::new(FileMap {
            root: root.clone(),
            files,
            failures: broken
                .iter()
                .map(|(key, b)| (key.clone(), (project.dialect(key), b.why.clone())))
                .collect(),
        }));
        // Where each broken file is, read before the project is shared.
        let places: HashMap<&String, PathBuf> = broken
            .iter()
            .map(|(key, broken)| {
                let place = match &broken.module {
                    None => path_of(root, key, project.dialect(key)),
                    Some(module) => root.join(module),
                };
                (key, place)
            })
            .collect();
        for (key, Broken { diagnostic, .. }) in &broken {
            // One of a test file is a failed test in the report.
            if !tests.contains(key) {
                eprintln!("{}:{diagnostic}", places[key].display());
            }
        }

        let project = Rc::new(RefCell::new(project));
        for key in &tests {
            let stem = name(key);
            let file = path_of(root, key, project.borrow().dialect(key))
                .to_string_lossy()
                .into_owned();
            // An engine a file: a test file starts from nothing.
            let engine = Engine::new();
            crate::render::register_offscreen(&engine);
            fake_media.install(&engine);
            // The network, as qmltestrunner has it: a test may fetch.
            ljos_platform::Platform::of(&engine)
                .set_fetcher(std::sync::Arc::new(ljos_platform::HttpFetcher::new()));
            ljos_test::qttest::register(&engine);
            // What the runner was started with, as qmltestrunner's tests
            // read its own.
            ljos_controls::set_application_arguments(&engine, std::env::args());
            // The engine would refuse the file too, but cannot say where
            // in it the import is.
            let missing = modules
                .get(key)
                .and_then(|uris| uris.iter().find(|uri| !engine.has_module(uri)));
            if let Some(uri) = missing {
                let line = import_line(project.borrow().source(key).unwrap_or_default(), uri);
                session.compile_failure(
                    stem,
                    &format!("module \"{uri}\" is not installed"),
                    Some((file, line)),
                );
                continue;
            }
            if let Some(Broken { diagnostic, .. }) = broken.get(key) {
                let file = places[key].to_string_lossy().into_owned();
                session.compile_failure(
                    stem,
                    &diagnostic.message,
                    Some((file, diagnostic.span.line)),
                );
                continue;
            }
            engine.set_component_source(source.clone());
            engine.set_component_text_compiler(Some(text_compiler(project.clone())));
            session.run_file(&engine, key, stem);
        }

        let why: BTreeMap<String, String> = broken
            .iter()
            .map(|(key, broken)| (key.clone(), broken.diagnostic.message.clone()))
            .collect();
        let host: Rc<RefCell<dyn TestHost>> = Rc::new(RefCell::new(script::Host::new(
            root.clone(),
            source,
            project,
            Rc::new(move |key: &str| why.get(key).cloned()),
            fake_media,
        )));
        for key in &typescript {
            let options = scripts.options.clone();
            ljos_test::script::run_file(&host, key, &options, &mut |result| {
                scripts.report(result);
            });
        }
        Ok(tests.len() + typescript.len())
    }
}

/// The JSON reports of both kinds of test as one: the totals added, the
/// tests one after the other.
fn merged(mut qml: serde_json::Value, typescript: serde_json::Value) -> serde_json::Value {
    for total in ["passed", "failed", "skipped"] {
        let sum = qml["totals"][total].as_u64().unwrap_or(0)
            + typescript["totals"][total].as_u64().unwrap_or(0);
        qml["totals"][total] = sum.into();
    }
    if let (Some(tests), Some(more)) = (qml["tests"].as_array_mut(), typescript["tests"].as_array())
    {
        tests.extend(more.iter().cloned());
    }
    qml
}

/// The modules a file imports that the runtime has to have: the ones no
/// file of the project is a type of, and whose types do not stand in.
fn runtime_modules(file: &CompiledFile) -> Vec<String> {
    file.imports
        .iter()
        .filter(|import| !import.in_project && !import.stands_in)
        .filter_map(|import| match &import.source {
            ImportSource::Module(uri) => Some(uri.clone()),
            ImportSource::Path(_) => None,
        })
        .collect()
}

/// A file that does not compile.
struct Broken {
    /// The module its error is in, if that is not the file itself.
    module: Option<String>,
    /// The first error.
    diagnostic: Diagnostic,
    /// What the engine says after the file's address when something needs it.
    why: String,
}

/// The compiled file, or the first thing that was wrong with it. A file
/// with a mistake is not loaded in part: Qt loads none of it either.
///
/// The error is the file's own (`None`), or that of a module it reaches,
/// with the module's key: a file whose module has an error does not run.
fn compiled(result: Result<Compiled, Vec<Diagnostic>>) -> Result<CompiledFile, Broken> {
    let first_error = |diagnostics: &[Diagnostic]| {
        diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
            .cloned()
    };
    match result {
        Ok(compiled) => {
            let error = compiled
                .all_diagnostics()
                .find(|(_, d)| d.severity == Severity::Error)
                .map(|(module, d)| (module.map(str::to_owned), d.clone()));
            match error {
                None => Ok(compiled.file),
                Some((module, diagnostic)) => Err(Broken {
                    why: compiled.failure_reason(),
                    module,
                    diagnostic,
                }),
            }
        }
        Err(diagnostics) => Err(Broken {
            why: ljos_compiler::failure_reason(&diagnostics),
            module: None,
            diagnostic: first_error(&diagnostics).unwrap_or_else(|| {
                // Only a file the parser gave up on fails without saying why.
                Diagnostic::error(
                    ljos_compiler::Code::Syntax,
                    "does not compile",
                    ljos_ir::SourceSpan::default(),
                )
            }),
        }),
    }
}

/// Compiles the text of `Qt.createQmlObject` and `createTemporaryQmlObject`
/// against the files of the tests.
fn text_compiler(project: Rc<RefCell<Project<QtTypeOracle>>>) -> ComponentTextCompiler {
    Rc::new(move |text: ComponentText<'_>| {
        let errors = |diagnostics: Vec<(Option<&str>, &Diagnostic)>| -> Vec<ComponentTextError> {
            diagnostics
                .into_iter()
                .filter(|(_, d)| d.severity == Severity::Error)
                .map(|(module, d)| {
                    let (line, column, message) = ljos_compiler::text_error(module, d);
                    ComponentTextError {
                        line,
                        column,
                        message,
                    }
                })
                .collect()
        };
        match compile_text(&mut project.borrow_mut(), text.key, text.text) {
            Ok(compiled) if !compiled.has_errors() => Ok(compiled.file),
            Ok(compiled) => Err(errors(compiled.all_diagnostics().collect())),
            Err(diagnostics) => Err(errors(diagnostics.iter().map(|d| (None, d)).collect())),
        }
    })
}

/// The files below `root`, and the modules of the import directories.
///
/// A module is one only where an import directory leads to it
/// (`<dir>/Some/Module/qmldir` is `Some.Module`), as Qt finds modules: a
/// `qmldir` that merely lies among the tests names none. So a test that
/// forgets its import path fails here as it fails on Qt.
fn project(root: &Path, imports: &[PathBuf]) -> anyhow::Result<Project<QtTypeOracle>> {
    // The loader knows which directories are not sources (build output,
    // hidden ones); it also takes every `qmldir` for a module, which is
    // why its files are put in a project of our own.
    let found = Project::load(root, QtTypeOracle).with_context(|| format!("{}", root.display()))?;
    let mut project = Project::new(QtTypeOracle);
    for key in found.files() {
        project.add_as(
            key,
            found.dialect(key),
            found.source(key).unwrap_or_default(),
        );
    }
    for (path, text) in found.scripts() {
        project.add_script(path, text);
    }
    for (path, text) in found.declarations() {
        project.add_declarations(path, text);
    }
    for (path, text) in found.shaders() {
        project.add_shader(path, text);
    }
    for (path, why) in found.unread_imports() {
        project.set_unread_import(path, Some(why.to_owned()));
    }
    let mut left_out = LeftOut::new();
    for (key, path, why) in found.left_out() {
        let name = ljos_ir::Dialect::of(&path.to_string_lossy())
            .map_or_else(|| key.to_owned(), |dialect| dialect.file_name(key));
        left_out.insert(path.to_owned(), (name, why.to_owned()));
    }
    for dir in imports {
        add_import(&mut project, root, dir, &mut left_out);
    }
    add_directories_above(&mut project, root, &mut left_out);
    add_scripts_outside(&mut project, root);
    add_shaders_outside(&mut project, root);
    // Said as `ljos check` says them: a test that misses a type would not
    // say why.
    for (name, why) in left_out.values() {
        let left = ljos_compiler::left_out_of(why);
        eprintln!("{name}:{left} [{}]", left.code);
    }
    Ok(project)
}

/// The files that are there and not read, by where they are: the name each
/// is told by, and why.
type LeftOut = BTreeMap<PathBuf, (String, String)>;

/// Adds the component files `paths`, all of one directory, that the project
/// does not have, by the rule its loader reads by: `.ljos` before the `.qml`
/// beside it, and a file that cannot be read keeps its name.
fn add_components(
    project: &mut Project<QtTypeOracle>,
    root: &Path,
    paths: Vec<PathBuf>,
    left_out: &mut LeftOut,
) {
    let mut files: Vec<(usize, ljos_ir::Dialect, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let dialect = ljos_ir::Dialect::of(&path.file_name()?.to_string_lossy())?;
            let order = ljos_ir::Dialect::READ_ORDER
                .iter()
                .position(|d| *d == dialect)?;
            Some((order, dialect, path))
        })
        .collect();
    files.sort_by(|a, b| (a.0, &a.2).cmp(&(b.0, &b.2)));
    // The file that has each name here, and why it is not read if it is not.
    let mut named: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for (_, dialect, path) in files {
        let key = key(root, &path);
        let name = dialect.file_name(&key);
        if let Some((first, why)) = named.get(&key) {
            let why = ljos_ir::files::left_for(first, why.as_deref());
            left_out.entry(path).or_insert((name, why));
            continue;
        }
        if project.source(&key).is_some() {
            continue;
        }
        let why = match ljos_compiler::read_source(&path) {
            Ok(text) => {
                project.add_as(&key, dialect, text);
                None
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                let why = ljos_compiler::why_unread(&e);
                left_out
                    .entry(path)
                    .or_insert_with(|| (name.clone(), why.clone()));
                Some(why)
            }
        };
        named.insert(key, (name, why));
    }
}

/// Reads the scripts the files import, for their types alone too, and the
/// declarations beside the JavaScript ones, that the walk over the root did
/// not come to: beside a file of a directory above the root or of an import
/// directory, or by a path that leads out of the root. A relative import is
/// the importing file's own (Qt's "Importing a JavaScript Resource from a
/// QML Document"), wherever that file is.
fn add_scripts_outside(project: &mut Project<QtTypeOracle>, root: &Path) {
    let mut read = std::collections::HashSet::new();
    loop {
        let (scripts, declarations) = project.unread_scripts();
        let scripts = scripts.into_iter().map(|key| (key, false));
        let declarations = declarations.into_iter().map(|key| (key, true));
        let unread: Vec<(String, bool)> = scripts
            .chain(declarations)
            .filter(|(key, _)| !read.contains(key))
            .collect();
        if unread.is_empty() {
            return;
        }
        for (key, declares) in unread {
            match ljos_compiler::read_source(&dir_of(root, &key)) {
                Ok(text) if declares => project.add_declarations(&key, text),
                Ok(text) => project.add_script(&key, text),
                // One that is not there is the compiler's to report.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => project.set_unread_import(&key, Some(ljos_compiler::why_unread(&e))),
            }
            read.insert(key);
        }
    }
}

/// Reads the shaders the files import that the walk over the root did not
/// come to, as [`add_scripts_outside`] reads scripts. A shader imports
/// nothing, so one pass reads them all.
fn add_shaders_outside(project: &mut Project<QtTypeOracle>, root: &Path) {
    for key in project.unread_shaders() {
        match ljos_compiler::read_source(&dir_of(root, &key)) {
            Ok(text) => project.add_shader(&key, text),
            // One that is not there is the compiler's to report.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => project.set_unread_import(&key, Some(ljos_compiler::why_unread(&e))),
        }
    }
}

/// Adds the directories the files import by a path that leads out of the
/// root (`import "../qml"` from a directory of tests), as Qt's runner
/// finds them, and then the ones those import, until no new one turns up.
/// The files of such a directory are its types; its `qmldir`, if it has
/// one, says which.
fn add_directories_above(project: &mut Project<QtTypeOracle>, root: &Path, left_out: &mut LeftOut) {
    let mut read = std::collections::HashSet::new();
    loop {
        let above: Vec<String> = project
            .front()
            .directories()
            .into_iter()
            .filter(|dir| dir == ".." || dir.starts_with("../"))
            .filter(|dir| !read.contains(dir))
            .collect();
        if above.is_empty() {
            return;
        }
        for dir in above {
            let at = dir_of(root, &dir);
            read.insert(dir);
            let Ok(entries) = std::fs::read_dir(&at) else {
                continue;
            };
            let paths = entries
                .flatten()
                .filter(|e| {
                    e.file_type()
                        .is_ok_and(|kind| kind.is_file() || kind.is_symlink())
                })
                .map(|e| e.path())
                .collect();
            add_components(project, root, paths, left_out);
            let qmldir = at.join("qmldir");
            if let Ok(text) = std::fs::read_to_string(&qmldir) {
                project.add_qmldir(&key(root, &at), &text);
            }
        }
    }
}

/// Adds the modules of an import directory, and its files where they are
/// not below the tests. The key of such a file leads out of the root
/// (`../imports/Things/Thing`), which is where it is.
fn add_import(
    project: &mut Project<QtTypeOracle>,
    root: &Path,
    import: &Path,
    left_out: &mut LeftOut,
) {
    let mut qmldirs = Vec::new();
    let mut stack = vec![import.to_owned()];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        seen += 1;
        if seen > MAX_IMPORT_DIRS {
            break;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut components = Vec::new();
        for entry in read.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // `file_type` does not follow links, so a link cannot lead
            // the walk round in a circle.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && !ljos_compiler::skipped_dir(&name) => stack.push(path),
                Ok(kind)
                    if (kind.is_file() || kind.is_symlink())
                        && ljos_ir::Dialect::of(&name).is_some() =>
                {
                    components.push(path);
                }
                Ok(kind) if kind.is_file() && name == "qmldir" => qmldirs.push(path),
                _ => {}
            }
        }
        add_components(project, root, components, left_out);
    }
    // A `qmldir` names files, which have to be there first.
    qmldirs.sort();
    for path in qmldirs {
        let (Some(dir), Ok(text)) = (path.parent(), std::fs::read_to_string(&path)) else {
            continue;
        };
        let at_its_place = ljos_front::discover::qmldir(&text)
            .is_some_and(|module| import.join(module.uri.replace('.', "/")) == dir);
        if at_its_place {
            project.add_qmldir(&key(root, dir), &text);
        }
    }
}

/// The line a file imports the module `uri` on, by its text: the compiled
/// file does not keep it. 0 when it is not found.
fn import_line(source: &str, uri: &str) -> u32 {
    let line = source.lines().position(|line| {
        line.trim_start()
            .strip_prefix("import")
            .filter(|rest| rest.starts_with(char::is_whitespace))
            .and_then(|rest| rest.trim_start().strip_prefix(uri))
            .is_some_and(|rest| !rest.starts_with(|c: char| c == '.' || c.is_alphanumeric()))
    });
    line.map_or(0, |i| u32::try_from(i + 1).unwrap_or(0))
}

/// A file's key: its path from the root without `.qml`, with forward
/// slashes; `..` leads out of the root.
fn key(root: &Path, path: &Path) -> String {
    let from: Vec<Component<'_>> = root.components().collect();
    let to: Vec<Component<'_>> = path.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_owned(); from.len() - common];
    parts.extend(
        to[common..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    let text = parts.join("/");
    ljos_ir::files::stem(&text).to_owned()
}

/// The file of a key, under its dialect's extension, without the `..` a
/// key may have.
fn path_of(root: &Path, key: &str, dialect: ljos_ir::Dialect) -> PathBuf {
    let mut path = dir_of(root, key);
    path.as_mut_os_string().push(".");
    path.as_mut_os_string().push(dialect.extension());
    path
}

/// The directory of a key that names one, without the `..` it may have.
fn dir_of(root: &Path, key: &str) -> PathBuf {
    let mut path = root.to_owned();
    for part in key.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    path
}

/// A key's last part: the file's name without `.qml`.
fn name(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// The compiled files of a directory and of what it imports, by key.
#[derive(Clone)]
struct Files(Rc<FileMap>);

struct FileMap {
    root: PathBuf,
    files: HashMap<String, Arc<CompiledFile>>,
    /// The files that do not compile, each with its dialect and why.
    failures: HashMap<String, (ljos_ir::Dialect, String)>,
}

impl Files {
    fn dialect(&self, key: &str) -> ljos_ir::Dialect {
        let FileMap {
            files, failures, ..
        } = &*self.0;
        let compiled = files.get(key).map(|f| f.dialect);
        compiled
            .or_else(|| failures.get(key).map(|(dialect, _)| *dialect))
            .unwrap_or(ljos_ir::Dialect::Qml)
    }
}

impl ComponentSource for Files {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        self.0.files.get(key).cloned()
    }

    fn failure(&self, key: &str) -> Option<String> {
        self.0.failures.get(key).map(|(_, why)| why.clone())
    }

    /// The file itself, so that a message names what an editor can open.
    fn url(&self, key: &str) -> String {
        format!(
            "file://{}",
            path_of(&self.0.root, key, self.dialect(key))
                .to_string_lossy()
                .replace('\\', "/")
        )
    }

    fn key(&self, url: &str) -> String {
        let url = url.split(['?', '#']).next().unwrap_or(url);
        match url.strip_prefix("file://") {
            Some(path) if path.starts_with('/') => key(&self.0.root, Path::new(path)),
            _ => ljos_ir::files::stem(url).to_owned(),
        }
    }

    /// A test suite may reach beside its directory, as `qmltestrunner` lets it.
    fn refuse_step_up(&self, _base: &str, _rel: &str) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_the_path_from_the_root() {
        let root = Path::new("/work/suite");
        assert_eq!(key(root, Path::new("/work/suite/tst_a.qml")), "tst_a");
        assert_eq!(
            key(root, Path::new("/work/suite/deep/tst_a.qml")),
            "deep/tst_a"
        );
        assert_eq!(
            key(root, Path::new("/work/imports/Things/Thing.qml")),
            "../imports/Things/Thing"
        );
        assert_eq!(
            key(root, Path::new("/work/imports/Things")),
            "../imports/Things"
        );
    }

    #[test]
    fn a_key_leads_back_to_its_file() {
        let root = Path::new("/work/suite");
        for path in [
            "/work/suite/tst_a.qml",
            "/work/suite/deep/tst_a.qml",
            "/work/imports/Things/Thing.qml",
        ] {
            let dialect = ljos_ir::Dialect::of(path).unwrap_or_default();
            assert_eq!(
                path_of(root, &key(root, Path::new(path)), dialect),
                Path::new(path)
            );
        }
        assert_eq!(name("deep/tst_a"), "tst_a");
        assert_eq!(name("tst_a"), "tst_a");
    }

    #[test]
    fn the_line_of_an_import_is_found_in_the_text() {
        let text = "import QtQuick\n  import Helpers.More 1.0\nimport Helpers\nItem {}\n";
        assert_eq!(import_line(text, "QtQuick"), 1);
        assert_eq!(import_line(text, "Helpers.More"), 2);
        assert_eq!(import_line(text, "Helpers"), 3);
        assert_eq!(import_line(text, "Nothing"), 0);
    }

    #[test]
    fn urls_and_keys_are_each_others_reverse() {
        let files = Files(Rc::new(FileMap {
            root: PathBuf::from("/work/suite"),
            files: HashMap::new(),
            failures: HashMap::new(),
        }));
        assert_eq!(files.url("deep/tst_a"), "file:///work/suite/deep/tst_a.qml");
        assert_eq!(files.key("file:///work/suite/deep/tst_a.qml"), "deep/tst_a");
        assert_eq!(
            files.url("../imports/Things/Thing"),
            "file:///work/imports/Things/Thing.qml"
        );
        assert_eq!(
            files.key("file:///work/imports/Things/Thing.qml?generation=2"),
            "../imports/Things/Thing"
        );
        // A bare key or file name is the file of that name.
        assert_eq!(files.key("Counter.qml"), "Counter");
        assert_eq!(files.key("Counter"), "Counter");
    }

    #[test]
    fn qts_spelling_of_the_import_option_is_read_for_this_command_only() {
        let args = |list: &[&str]| -> Vec<OsString> { arguments(list.iter().map(OsString::from)) };
        assert_eq!(
            args(&["ljos", "test", "suite", "-import", "imports"]),
            ["ljos", "test", "suite", "--import", "imports"].map(OsString::from)
        );
        assert_eq!(
            args(&["ljos", "run", "-import"]),
            ["ljos", "run", "-import"].map(OsString::from)
        );
    }
}
