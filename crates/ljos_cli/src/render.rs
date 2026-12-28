//! `ljos render`: loads a QML project without a window, lets a stated time
//! pass on a virtual clock, and writes a picture of what it shows.
//!
//! It is the renderer the gallery (`mise run gallery`) gives `qml-compare`.
//! The last line of standard output is a JSON object that says what
//! happened (how many files compiled, what stopped the example, what the
//! program logged), whether or not a picture was written; that is the
//! protocol `qml-compare run` reads. The exit status is 0 only when the
//! picture was written.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use anyhow::Context as _;
use clap::Args;
use ljos::dev::{EngineOracle, EngineType};
use ljos_a11y::{ColorScheme, HostPrefs};
use ljos_compiler::{Severity, compile_roots_compat};
use ljos_engine::{Engine, LogLevel, MapSource};
use ljos_front::TypeOracle;
use serde_json::{Value, json};

/// The size of a root that says none, in logical pixels.
pub(crate) const DEFAULT_SIZE: (u32, u32) = (800, 600);

#[derive(Args)]
pub struct Render {
    /// The project directory: every `.qml` file below it is part of it.
    dir: PathBuf,
    /// The entry file, relative to the directory.
    #[arg(long, default_value = "Main.qml")]
    entry: String,
    /// The window's size in logical pixels. Without it, the root's own
    /// size, as `qml6` opens a window, and 800x600 for a side it leaves
    /// at 0.
    #[arg(long, value_parser = parse_size, value_name = "WxH")]
    size: Option<(u32, u32)>,
    /// Device pixels a logical pixel: 2 draws the picture a Retina
    /// display shows, twice the size in each direction.
    #[arg(long, default_value_t = 1.0, value_name = "FACTOR")]
    scale: f32,
    /// Read the roles of `Ljos.Design` from FILE instead of from the
    /// `theme.json` nearest the entry, in its directory or one above it up
    /// to the project's.
    #[arg(long, value_name = "FILE")]
    theme: Option<PathBuf>,
    /// Milliseconds of application time to let pass before the picture.
    #[arg(long, default_value_t = 1500, value_name = "MS")]
    settle: u64,
    /// Where the PNG goes.
    #[arg(long)]
    out: PathBuf,
    /// A gallery example id (of `corpus/examples.json`) whose native
    /// backends to register on the Engine before the project is compiled
    /// and loaded, as the example's own program registers its types when
    /// run under Qt. Without it, nothing is registered: a plain render
    /// of a user project is unaffected. `mise run gallery` passes the id
    /// `qml-compare` gives it (`QML_COMPARE_ID`).
    #[arg(long, value_name = "ID")]
    example: Option<String>,
    /// Pins the wall clock a script's `Date` sees to this RFC 3339 time
    /// (`2026-10-11T17:57:09Z`); it then moves with the settle time. The
    /// gallery passes the time the Qt picture was captured at, so a clock
    /// example is the same picture on every run.
    #[arg(long, value_parser = parse_now, value_name = "RFC3339")]
    now: Option<f64>,
    /// Sets text in the fonts installed on the machine, the way a desktop
    /// application does, with the platform's substitute for a family it
    /// lacks. Without it, text is set in the bundled font only and the
    /// picture is the same on every machine. `mise run gallery` passes it:
    /// the qml6 pictures it compares with were drawn with the machine's
    /// fonts.
    #[arg(long)]
    system_fonts: bool,
    /// Fetches what the project asks the network for (a feed, a remote
    /// picture) and opens its WebSockets, as the program would when run.
    /// Without it every fetch and socket fails at once as having no
    /// network, and the picture is the same
    /// on every run. `mise run gallery` passes it: qml6 fetches when it
    /// takes its pictures.
    #[arg(long)]
    network: bool,
    /// Leaves a root `Window`'s own colour out of the picture: its items
    /// on nothing, transparent where none paints, as Qt's `grabToImage`
    /// of the window's content item takes it. Without it, the window's
    /// colour is behind its items, as the window shows it on the desktop.
    /// `mise run gallery` passes it: its qml6 pictures are taken that way
    /// (`corpus/harness/reference.qml`).
    #[arg(long)]
    without_window_colour: bool,
    /// `lower`: each file in Qt's QML is lowered to Ljós's API
    /// (`Ljos.Ui`) as it loads, as `ljos migrate` would write it; a file
    /// the pass cannot lower whole is compiled as it is written.
    #[arg(long, value_enum, default_value_t = Compat::Keep)]
    compat: Compat,
    /// The UI language the application is shown in (`is`, `pt-BR`), as a
    /// person whose system is set to it sees it: its catalogue in `i18n/`
    /// translates the text. Without it, `en-US`, the same on every machine.
    #[arg(long, value_name = "LANGUAGE")]
    language: Option<String>,
    /// The colour scheme the system says it is in, from before the first
    /// frame, as a person whose system is set dark or light sees the
    /// program: `App.hints.colorScheme` reads it from the start. Without
    /// it, light, the same on every machine.
    #[arg(long, value_enum, value_name = "SCHEME")]
    color_scheme: Option<Scheme>,
    /// The system `Qt.platform.os` names (`osx`, `windows`, `linux`,
    /// `ios`, `android`), to see the program as it is laid out there.
    /// Without it, the system the renderer runs on.
    #[arg(long, value_name = "OS")]
    platform: Option<String>,
    /// Logical pixels of title bar over the top of the window, as a
    /// window that draws under its title bar (`Qt.ExpandedClientAreaHint`
    /// on macOS) has: `SafeArea.margins.top` reads it. Without it, 0.
    #[arg(long, value_name = "PX")]
    title_bar: Option<f64>,
    #[command(flatten)]
    fake_media: crate::fake_media::FakeMedia,
}

/// What is done with a file written in Qt's QML (docs/DIALECT.md).
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Compat {
    /// Compiled as it is written.
    Keep,
    /// Lowered to Ljós's API first.
    Lower,
}

/// A colour scheme the system may be in.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Scheme {
    Dark,
    Light,
}

impl From<Scheme> for ColorScheme {
    fn from(scheme: Scheme) -> Self {
        match scheme {
            Scheme::Dark => ColorScheme::Dark,
            Scheme::Light => ColorScheme::Light,
        }
    }
}

fn parse_now(text: &str) -> Result<f64, String> {
    ljos_runtime::parse_rfc3339_ms(text)
        .ok_or_else(|| format!("{text:?} is not an RFC 3339 time such as 2026-10-11T17:57:09Z"))
}

pub(crate) fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let wrong = || format!("{text:?} is not a size such as 800x600");
    let (w, h) = text.split_once(['x', 'X']).ok_or_else(wrong)?;
    let side = |s: &str| {
        s.trim()
            .parse::<u32>()
            .ok()
            .filter(|v| (1..=16_384).contains(v))
            .ok_or_else(wrong)
    };
    Ok((side(w)?, side(h)?))
}

/// What one run found out, in the words `qml-compare` reads.
#[derive(Default)]
struct Notes {
    files: usize,
    compiled: usize,
    entry_compiles: bool,
    error: Option<String>,
    compile_errors: BTreeMap<String, String>,
    said: Vec<(String, u32)>,
}

impl Notes {
    fn json(&self) -> Value {
        json!({
            "files": self.files,
            "compiled": self.compiled,
            "entryCompiles": self.entry_compiles,
            "error": self.error,
            "compileErrors": self.compile_errors,
            "said": self.said.iter().map(|(text, times)| json!({"text": text, "times": times})).collect::<Vec<_>>(),
        })
    }
}

/// The first line of a message: the rest is a stack or a list.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim()
}

/// Messages the program logged, each once with how many times.
#[derive(Clone, Default)]
struct Said(Rc<RefCell<Vec<(String, u32)>>>);

impl Said {
    fn add(&self, text: &str) {
        let mut all = self.0.borrow_mut();
        match all.iter_mut().find(|(t, _)| t == text) {
            Some((_, times)) => *times += 1,
            None => all.push((text.to_owned(), 1)),
        }
    }
}

impl Render {
    /// Whether the picture was written.
    pub fn run(self) -> bool {
        let mut notes = Notes::default();
        let outcome = self.render(&mut notes);
        if let Err(e) = &outcome {
            // A fault of the example is data for the report, not of the tool.
            let text = format!("{e:#}");
            eprintln!("ljos: {text}");
            notes.error.get_or_insert(text);
        }
        println!("{}", notes.json());
        outcome.is_ok()
    }

    fn render(&self, notes: &mut Notes) -> anyhow::Result<()> {
        self.render_under(notes, HostPrefs::from_environment())
    }

    /// Renders with `host` as what the system says: the environment's
    /// glass settings for a run, a test's own for a test, so a test is the
    /// same picture whatever the machine's environment.
    fn render_under(&self, notes: &mut Notes, host: HostPrefs) -> anyhow::Result<()> {
        // `--color-scheme` is what the system says, over what `host` does.
        let host = HostPrefs {
            color_scheme: self
                .color_scheme
                .map(ColorScheme::from)
                .or(host.color_scheme),
            ..host
        };
        let dir = self
            .dir
            .canonicalize()
            .with_context(|| format!("{}", self.dir.display()))?;
        let key = ljos_ir::files::stem(&self.entry).to_owned();

        // The Engine first: with `--example`, the backends are registered
        // before the project is compiled, so that the compiler knows the
        // example's own types (a native type is in no table of types) and
        // not only the runtime does.
        let engine = Engine::new();
        // Before any script runs: the first one reads it.
        if let Some(os) = &self.platform {
            ljos_platform::Platform::of(&engine).set_os(os);
        }
        if let Some(height) = self.title_bar {
            ljos_quick::set_safe_area_insets(&engine, 0.0, height, 0.0, 0.0);
        }
        // Before anything measures text: the engine is the thread's, and the
        // bundled one is made on first use.
        ljos::render::set_fonts(if self.system_fonts {
            ljos::render::Fonts::System
        } else {
            ljos::render::Fonts::Bundled
        });
        register_offscreen(&engine);
        // The glass settings the shell takes from LJOS_LIQUID_GLASS,
        // LJOS_GLASS_LOOK and LJOS_GLASS_TINT, so a render shows a tint
        // the machine's system does not have (tools/liquid-glass-reference
        // sweeps them). Before the project is made, so nothing binds to the
        // defaults first.
        if host != HostPrefs::default() {
            ljos_quick::report_system_prefs(&engine, host);
        }
        self.fake_media.install(&engine);
        // The picture is taken on a virtual clock, which real sockets would
        // not keep: connections go over the network inside the program,
        // which does, and the picture is the same on every run.
        #[cfg(feature = "webrtc")]
        ljos_webrtc::set_network(&engine, ljos_webrtc::Network::Memory);
        if self.network {
            ljos_platform::Platform::of(&engine)
                .set_fetcher(std::sync::Arc::new(ljos_platform::HttpFetcher::new()));
        } else {
            // A socket that connected would have the picture depend on its
            // server answering before the picture is taken.
            ljos_websockets::set_network(&engine, ljos_websockets::Network::None);
        }
        register_example(&engine, self.example.as_deref());
        // As if the program were started on the entry file, as Qt's
        // launcher is.
        ljos_controls::set_application_arguments(
            &engine,
            [
                crate::run::program(),
                self.dir.join(&self.entry).display().to_string(),
            ],
        );
        let source = match &self.example {
            Some(_) => compile(
                &dir,
                &key,
                notes,
                EngineOracle::from_engine(&engine),
                self.compat,
            )?,
            None => compile(&dir, &key, notes, oracle_for_modules(), self.compat)?,
        };
        // Before the root is made, so nothing binds to the module's own
        // roles first. A theme that is refused stops the render, as a file
        // that does not compile does.
        let theme = crate::run::read_theme(self.theme.as_deref(), &dir.join(&self.entry), &dir)?;
        ljos_design_qml::theme::apply(&engine, theme.as_ref())
            .map_err(crate::run::theme_refused)?;
        let said = Said::default();
        let (width, height) = self.size.unwrap_or(DEFAULT_SIZE);
        let picture = ljos::render::Picture::new(width, height).scale(self.scale);
        let picture = if self.size.is_none() {
            picture.root_sized()
        } else {
            picture
        }
        .settle(self.settle);
        let picture = if self.without_window_colour {
            picture.without_window_colour()
        } else {
            picture
        };
        picture.install(&engine);
        engine.set_wall_clock_origin(self.now);
        let sink = said.clone();
        engine.set_log_handler(move |entry| {
            if matches!(entry.level, LogLevel::Warning | LogLevel::Critical) {
                sink.add(first_line(&entry.message));
            }
        });
        engine.set_component_source(source);
        // Read when the first text is made; most programs make none.
        ljos::dev::install_text_compiler(&engine, &[dir.as_path()]);
        stage_resources(&engine, &dir);
        let main = dir.join(&self.entry);
        load_catalogues(&engine, main.parent().unwrap_or(&dir), &mut |line| {
            eprintln!("{line}");
        });
        if let Some(language) = &self.language {
            engine.set_ui_language(language);
        }
        let root = engine
            .create_from_url(&key, None, example_properties(self.example.as_deref()))
            .map_err(|e| anyhow::anyhow!("{e}"));
        notes.said.clear();
        let root = root.inspect_err(|_| notes.said = said.0.borrow().clone())?;
        launch_example(&engine, root, self.example.as_deref());
        let png = picture
            .png(&engine, root)
            .map_err(|e| anyhow::anyhow!("{e}"));
        notes.said = said.0.borrow().clone();
        let png = png?;
        if let Some(parent) = self.out.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&self.out, png).with_context(|| format!("writing {}", self.out.display()))
    }
}

/// The directory beside an application's main file that holds its
/// catalogues, one file per language.
pub(crate) const CATALOGUES: &str = "i18n";

/// Installs every catalogue in [`CATALOGUES`] beside the main file, in
/// `dir`: a `.po` file (its language the header's `Language:`, else the
/// file's name), a `.ts` file of Qt Linguist, a compiled `.ljl`. The UI
/// language picks among them as among any installed catalogues. One that
/// cannot be read is said on `say` and left out; the others still load.
/// A directory that is not there is no catalogue, and nothing is said;
/// one that cannot be read is said.
pub(crate) fn load_catalogues(engine: &Engine, dir: &Path, say: &mut dyn FnMut(&str)) {
    let entries = match std::fs::read_dir(dir.join(CATALOGUES)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            say(&format!(
                "ljos: {CATALOGUES}: {error}; no catalogue is loaded"
            ));
            return;
        }
    };
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) if entry.path().is_file() => files.push(entry.path()),
            Ok(_) => {}
            Err(error) => say(&format!(
                "ljos: {CATALOGUES}: {error}; a file of it is not loaded"
            )),
        }
    }
    // In name order, so two catalogues of one language are installed in
    // the same order on every machine.
    files.sort();
    for path in files {
        let name = format!(
            "{CATALOGUES}/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        match read_catalogue(&path, &name) {
            Ok(Some(messages)) => engine.install_catalog(messages),
            Ok(None) => {}
            Err(error) => say(&format!("ljos: {name}: {error}; it is not loaded")),
        }
    }
}

/// The catalogue in `path`, or `None` for a file of another kind.
fn read_catalogue(path: &Path, name: &str) -> anyhow::Result<Option<Box<dyn ljos_i18n::Messages>>> {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    Ok(Some(match extension {
        "po" => {
            Box::new(ljos_i18n::po::PoFile::parse(&std::fs::read_to_string(path)?)?.catalog(name))
        }
        "ts" => {
            let text = std::fs::read_to_string(path)?;
            // A `.ts` is as often a TypeScript module the application keeps
            // here (helpers, `msg` descriptors) as a Qt Linguist catalogue.
            if !crate::i18n::is_catalogue(&text) {
                return Ok(None);
            }
            Box::new(ljos_i18n::ts::TsFile::read(&text)?.catalog())
        }
        "ljl" => Box::new(ljos_i18n::Ljl::open(std::fs::read(path)?)?),
        _ => return Ok(None),
    }))
}

/// Makes the pictures the project's build keeps inside its program
/// (`qrc:/qt/qml/<Module>/icons/a.svg`, as `qt_add_qml_module` lays out a
/// module's `RESOURCES`) loadable by the address the program names them by.
pub(crate) fn stage_resources(engine: &Engine, dir: &Path) {
    if let Ok(files) = ljos_compiler::resources(dir) {
        stage(engine, &files);
    }
    if let Ok(dirs) = ljos_compiler::resource_dirs(dir) {
        mount(engine, &dirs);
    }
}

/// Makes each directory of `dirs` (address, path) what the addresses under
/// it name: a module's files are found where `qrc:/qt/qml/<uri as a path>/`
/// says, listed in the build or not, for whatever loads them.
pub(crate) fn mount(engine: &Engine, dirs: &[(String, std::path::PathBuf)]) {
    let platform = ljos::prelude::Platform::of(engine);
    let images = ljos_quick::ImageStore::of(engine);
    for (address, dir) in dirs {
        platform.mount_resources(address, dir.clone());
        images.mount_resources(address, dir.clone());
    }
}

/// Stages `files` (address, path), each read when it is first asked for.
pub(crate) fn stage(engine: &Engine, files: &[(String, std::path::PathBuf)]) {
    const PICTURES: [&str; 7] = ["png", "jpg", "jpeg", "gif", "bmp", "svg", "webp"];
    let images = ljos_quick::ImageStore::of(engine);
    let platform = ljos::prelude::Platform::of(engine);
    for (address, path) in files {
        platform.register_resource_file(address, path.clone());
        let picture = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)));
        if picture {
            images.register_resource_file(address.clone(), path.clone());
        }
    }
}

/// Registers the modules Ljós has besides QtQuick, its controls and
/// multimedia, which a shipped application registers only when it uses
/// them: `ljos run`, `render` and `test` stand where `qml6` and
/// `qmltestrunner` do, which have every module Qt installed.
pub(crate) fn register_modules(engine: &Engine) {
    ljos_localstorage::register(engine);
    ljos_xml::register(engine);
    ljos_jsonmodel::register(engine);
    // Packages compile the source they carry as `ljos run` compiles it.
    ljos_packages_qml::register_compiling(engine, std::sync::Arc::new(crate::package::Compiler));
    ljos_lottie::register(engine);
    ljos_pdf::register(engine);
    ljos_quick3d::register(engine);
    ljos_quick3d_physics::register(engine);
    ljos_timeline::register(engine);
    ljos_folderlistmodel::register(engine);
    ljos_positioning::register(engine);
    ljos_websockets::register(engine);
    #[cfg(feature = "webengine")]
    ljos_webengine::register(engine);
    #[cfg(feature = "webrtc")]
    ljos_webrtc::register(engine);
}

/// Registers what a run with no window and no device has: every module,
/// sound that plays nowhere, since the clock is virtual and a device would
/// play at the wrong pace, and databases in memory, so that a run leaves
/// no file behind for the next to find. Shared with `audit` and `test`.
pub(crate) fn register_offscreen(engine: &Engine) {
    ljos_quick::register(engine);
    ljos_controls::register(engine);
    ljos_styles::register(engine);
    ljos_media::register(engine);
    ljos_media::use_null_audio(engine);
    register_modules(engine);
    ljos_localstorage::set_storage(engine, ljos_localstorage::Storage::Memory);
}

/// Registers the backends of the gallery example `example` on `engine`;
/// without an example, nothing. Shared with `ljos run --example`.
pub(crate) fn register_example(engine: &Engine, example: Option<&str>) {
    if let Some(id) = example {
        ljos_gallery_backends::register(engine, id);
    }
}

/// What the launcher of the gallery example `example` gives its root
/// object; without an example, nothing. Shared with `ljos run --example`.
pub(crate) fn example_properties(example: Option<&str>) -> Vec<(String, ljos_engine::Value)> {
    example
        .map(ljos_gallery_backends::initial_properties)
        .unwrap_or_default()
}

/// Calls what the launcher of the gallery example `example` calls on its
/// root once it is made. Shared with `ljos run --example`.
pub(crate) fn launch_example(engine: &Engine, root: ljos_engine::ObjectId, example: Option<&str>) {
    let calls = example.map_or(&[][..], ljos_gallery_backends::launcher_calls);
    for call in calls {
        if let Err(e) = engine.invoke_by_name(root, call, &[]) {
            engine.log(LogLevel::Warning, "gallery", format!("{call}: {e}"));
        }
    }
}

/// What a program with no types of its own compiles against: the table,
/// and the types of an opt-in module this build registers that the
/// table only has as Qt's (QtWebEngine with `webengine`), which would
/// otherwise stand in.
pub(crate) fn oracle_for_modules() -> EngineOracle {
    #[cfg(feature = "webengine")]
    {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        ljos_controls::register(&engine);
        ljos_styles::register(&engine);
        ljos_webengine::register(&engine);
        EngineOracle::from_engine(&engine)
    }
    #[cfg(not(feature = "webengine"))]
    EngineOracle::table_only()
}

/// The compiler's knowledge of an example's types: the table of types as
/// usual, and the native types registered for the example on top of it.
/// Shared with `ljos run --example`, which compiles before its shell
/// Engine exists.
pub(crate) fn oracle_for_example(id: &str) -> EngineOracle {
    // Describing every type of an Engine of the standard modules takes
    // longer than the shell takes to register them (20 ms against 13 in
    // todolist), and the first object waits for the compile: an example
    // with no types of its own compiles as a program without one does.
    if !ljos_gallery_backends::has_backends(id) {
        return oracle_for_modules();
    }
    let engine = Engine::new();
    ljos_quick::register(&engine);
    ljos_controls::register(&engine);
    ljos_styles::register(&engine);
    ljos_media::register(&engine);
    register_modules(&engine);
    register_example(&engine, Some(id));
    EngineOracle::from_engine(&engine)
}

/// A project compiled whole: every file that compiled, and for each one
/// that did not, why, which whatever makes an object of it is told. The
/// gallery's report counts the project's files, so a render compiles them
/// all; `ljos run` compiles only what the entry reaches (`demand.rs`).
struct Loaded {
    source: MapSource,
    files: usize,
    compiled: usize,
    /// The first error of each file that did not compile, by file name.
    compile_errors: BTreeMap<String, String>,
    /// The entry is in the project.
    entry_seen: bool,
    /// The entry's own first error, with its name.
    entry_error: Option<String>,
    /// Every file's key.
    keys: std::collections::BTreeSet<String>,
    /// The first error of each file that did not compile, with its name,
    /// by key.
    errors: BTreeMap<String, String>,
}

impl Loaded {
    /// The source, unless the entry cannot be made: it is not in the
    /// project, or it did not compile.
    fn into_source(self, dir: &Path, entry: &str) -> anyhow::Result<MapSource> {
        if let Some(error) = self.entry_error {
            anyhow::bail!("{error}");
        }
        if !self.entry_seen {
            anyhow::bail!("{entry}.qml is not in {}", dir.display());
        }
        Ok(self.source)
    }
}

/// Compiles every file under `dir` against `oracle`, as Qt loads a
/// program: a file with a mistake stops nothing until an object of it is
/// made, so only the entry's own mistake stops the program.
fn load_project<O: TypeOracle<Type = EngineType>>(
    dir: &Path,
    import_path: &[PathBuf],
    entry: &str,
    oracle: O,
    compat: Compat,
) -> anyhow::Result<Loaded> {
    let base = format!("file://{}", dir.to_string_lossy().replace('\\', "/"));
    let mut out = Loaded {
        source: MapSource::new().with_base_url(base),
        files: 0,
        compiled: 0,
        compile_errors: BTreeMap::new(),
        entry_seen: false,
        entry_error: None,
        keys: std::collections::BTreeSet::new(),
        errors: BTreeMap::new(),
    };
    let lower = compat == Compat::Lower;
    let roots: Vec<&Path> = std::iter::once(dir)
        .chain(import_path.iter().map(PathBuf::as_path))
        .collect();
    for r in
        compile_roots_compat(&roots, oracle, lower).with_context(|| format!("{}", dir.display()))?
    {
        if r.replaced {
            // Its key is the other file's: nothing here to run or to fail.
            for d in r.result.as_ref().err().into_iter().flatten() {
                eprintln!("{}: {d}", r.name());
            }
            continue;
        }
        // Nothing of the project need name it, so nothing else would say it.
        for d in r.result.as_ref().err().into_iter().flatten() {
            if d.code == ljos_compiler::Code::LeftOut {
                eprintln!("{}: {d}", r.name());
            }
        }
        out.files += 1;
        out.entry_seen |= r.key == entry;
        out.keys.insert(r.key.clone());
        // A file of the import path is not below the project's base: its
        // own URL, so that what it resolves (`Qt.resolvedUrl`, an image,
        // a script it imports) is found beside it.
        if let Some(path) = r.path.as_deref()
            && !path.starts_with(dir)
        {
            let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
            out.source
                .insert_url(r.key.clone(), ljos_engine::file_url(&path));
        }
        match r.usable() {
            Ok(_) => {}
            Err(why) => {
                // The compiler's own words for the report; the loader's
                // for whatever makes an object of the file.
                // A module's error is said after the module's path.
                let first = match &r.result {
                    Ok(c) => c
                        .diagnostics
                        .iter()
                        .find(|d| d.severity == Severity::Error)
                        .map_or_else(|| c.failure_reason(), ToString::to_string),
                    Err(ds) => ds
                        .first()
                        .map_or_else(|| "does not compile".to_owned(), ToString::to_string),
                };
                out.source.insert_failure_as(r.key.clone(), r.dialect, why);
                out.compile_errors.insert(r.name(), first.clone());
                out.errors
                    .insert(r.key.clone(), format!("{}:{first}", r.name()));
                if r.key == entry {
                    out.entry_error = Some(format!("{}:{first}", r.name()));
                }
                continue;
            }
        }
        let Ok(c) = r.result else { continue };
        out.compiled += 1;
        out.source.insert(r.key, c.file);
    }
    Ok(out)
}

/// [`load_project`] for what needs only the source (`ljos audit`): a
/// project whose files import the modules and files below each of
/// `import_path` too, with each of `entries` a file of it that must
/// compile.
pub(crate) fn load_with<O: TypeOracle<Type = EngineType>>(
    dir: &Path,
    import_path: &[PathBuf],
    entries: &[String],
    oracle: O,
) -> anyhow::Result<MapSource> {
    let loaded = load_project(dir, import_path, "", oracle, Compat::Keep)?;
    if let Some(error) = entries.iter().find_map(|entry| loaded.errors.get(entry)) {
        anyhow::bail!("{error}");
    }
    if let Some(missing) = entries.iter().find(|entry| !loaded.keys.contains(*entry)) {
        anyhow::bail!("{missing}.qml is not in {}", dir.display());
    }
    Ok(loaded.source)
}

/// [`load_project`], told in `notes`.
fn compile<O: TypeOracle<Type = EngineType>>(
    dir: &Path,
    entry: &str,
    notes: &mut Notes,
    oracle: O,
    compat: Compat,
) -> anyhow::Result<MapSource> {
    let loaded = load_project(dir, &[], entry, oracle, compat)?;
    notes.files = loaded.files;
    notes.compiled = loaded.compiled;
    notes.compile_errors = loaded.compile_errors.clone();
    notes.entry_compiles = loaded.entry_seen && loaded.entry_error.is_none();
    loaded.into_source(dir, entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    fn render(dir: &Path, entry: &str) -> (anyhow::Result<()>, Notes, PathBuf) {
        render_at(dir, entry, 1.0)
    }

    fn render_at(dir: &Path, entry: &str, scale: f32) -> (anyhow::Result<()>, Notes, PathBuf) {
        render_with(dir, entry, scale, false)
    }

    fn render_on(dir: &Path, entry: &str, network: bool) -> (anyhow::Result<()>, Notes, PathBuf) {
        render_with(dir, entry, 1.0, network)
    }

    fn render_with(
        dir: &Path,
        entry: &str,
        scale: f32,
        network: bool,
    ) -> (anyhow::Result<()>, Notes, PathBuf) {
        let out = dir.join(format!("out-{scale}.png"));
        let r = Render {
            dir: dir.to_owned(),
            entry: entry.to_owned(),
            size: Some((40, 30)),
            scale,
            settle: 100,
            out: out.clone(),
            example: None,
            now: None,
            system_fonts: false,
            network,
            without_window_colour: false,
            color_scheme: None,
            platform: None,
            title_bar: None,
            theme: None,
            compat: Compat::Keep,
            language: None,
            fake_media: Default::default(),
        };
        let mut notes = Notes::default();
        let result = r.render_under(&mut notes, HostPrefs::default());
        (result, notes, out)
    }

    /// Serves `body` once, as `type`, at the URL it returns.
    fn serve_once(body: &'static str, kind: &'static str) -> String {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/picture.svg", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            // The request's head, so the reply is not written into a
            // socket the client has not finished with.
            let mut seen = Vec::new();
            let mut byte = [0u8; 1];
            while !seen.ends_with(b"\r\n\r\n") {
                match stream.read(&mut byte) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => seen.push(byte[0]),
                }
            }
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        });
        url
    }

    #[test]
    fn a_scale_of_2_draws_twice_the_pixels_not_a_1x_picture_enlarged() {
        // A black disc: at 2x its curved edge is antialiased over device
        // pixels half the size, so the picture is not the 1x one with each
        // pixel doubled.
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle { width: 40; height: 30; color: \"white\"\n  Rectangle { x: 5; y: 5; width: 20; height: 20; radius: 10; color: \"black\" }\n}\n",
        )]);
        let picture = |scale| {
            let (result, _, out) = render_at(dir.path(), "Main.qml", scale);
            result.unwrap();
            ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap()
        };
        let (one, two) = (picture(1.0), picture(2.0));
        assert_eq!((one.width, one.height), (40, 30));
        assert_eq!((two.width, two.height), (80, 60));
        let differ = (0..60)
            .flat_map(|y| (0..80).map(move |x| (x, y)))
            .filter(|&(x, y)| two.pixel(x, y)[0].abs_diff(one.pixel(x / 2, y / 2)[0]) > 40)
            .count();
        assert!(
            differ >= 8,
            "{differ} device pixels differ from the enlarged 1x picture"
        );
    }

    #[test]
    fn with_network_what_the_project_fetches_is_in_the_picture() {
        let url = serve_once(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"30\"><rect width=\"40\" height=\"30\" fill=\"#0000ff\"/></svg>",
            "image/svg+xml",
        );
        let dir = project(&[(
            "Main.qml",
            &format!(
                "import QtQuick\nRectangle {{ width: 40; height: 30; color: \"red\"\n  Image {{ anchors.fill: parent; source: \"{url}\" }}\n}}\n"
            ),
        )]);
        let out = dir.path().join("out.png");
        let r = Render {
            dir: dir.path().to_owned(),
            entry: "Main.qml".to_owned(),
            size: Some((40, 30)),
            scale: 1.0,
            settle: 0,
            out: out.clone(),
            example: None,
            now: None,
            system_fonts: false,
            network: true,
            without_window_colour: false,
            color_scheme: None,
            platform: None,
            title_bar: None,
            theme: None,
            compat: Compat::Keep,
            language: None,
            fake_media: Default::default(),
        };
        r.render_under(&mut Notes::default(), HostPrefs::default())
            .unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [0, 0, 255, 255]);
    }

    #[test]
    fn the_glass_settings_of_the_environment_reach_the_project() {
        // As LJOS_LIQUID_GLASS=1 LJOS_GLASS_TINT=0.25 say them (the reader
        // is HostPrefs::from_environment, the shell's).
        let said = HostPrefs::from_lookup(|name| match name {
            "LJOS_LIQUID_GLASS" => Some("1".to_owned()),
            "LJOS_GLASS_TINT" => Some("0.25".to_owned()),
            _ => None,
        });
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle { width: 40; height: 30\n  color: Qt.styleHints.liquidGlass && Qt.styleHints.glassTint === 0.25 ? \"blue\" : \"red\"\n}\n",
        )]);
        let out = dir.path().join("out.png");
        let r = Render {
            dir: dir.path().to_owned(),
            entry: "Main.qml".to_owned(),
            size: Some((40, 30)),
            scale: 1.0,
            settle: 0,
            out: out.clone(),
            example: None,
            now: None,
            system_fonts: false,
            network: false,
            theme: None,
            compat: Compat::Keep,
            language: None,
            fake_media: Default::default(),
            without_window_colour: false,
            color_scheme: None,
            platform: None,
            title_bar: None,
        };
        r.render_under(&mut Notes::default(), said).unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [0, 0, 255, 255]);
        // Saying nothing leaves the project's own defaults.
        r.render_under(&mut Notes::default(), HostPrefs::default())
            .unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [255, 0, 0, 255]);
    }

    /// The Liquid Glass kit's scenes (tools/liquid-glass-reference) compile
    /// and render the way its run.sh renders them on the Mac: a copy of
    /// scenes/ with the appearance and the tint written in, through
    /// `--example liquid-glass-reference`. The kit is compiled nowhere else
    /// on Linux, so a scene that stops compiling (#942 round 5: `along` in
    /// Glass.ljos) is found here and not by the Mac's next round.
    #[test]
    fn the_liquid_glass_kits_scenes_compile() {
        let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/liquid-glass-reference");
        let table: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(kit.join("scenes.json")).unwrap())
                .unwrap();
        let scenes: Vec<(String, String)> = table
            .as_object()
            .unwrap()
            .iter()
            .filter(|(name, _)| !name.starts_with('_'))
            .map(|(name, scene)| (name.clone(), scene["entry"].as_str().unwrap().to_owned()))
            .collect();
        assert!(scenes.len() >= 9, "scenes.json lists {scenes:?}");
        // run.sh's two edits per pass; each must still find its line.
        for (dark, tint) in [(false, "0"), (true, "0.5")] {
            let dir = tempfile::tempdir().unwrap();
            for file in std::fs::read_dir(kit.join("scenes")).unwrap() {
                let file = file.unwrap().path();
                let mut text = std::fs::read_to_string(&file).unwrap();
                if file.file_name().unwrap() == "Glass.ljos" {
                    let line = "readonly property real tintAmount: tinted ? 1 : 0";
                    assert!(
                        text.contains(line),
                        "Glass.ljos's tintAmount line moved; fix run.sh"
                    );
                    text =
                        text.replace(line, &format!("readonly property real tintAmount: {tint}"));
                    if dark {
                        let line = "readonly property bool dark: false";
                        assert!(
                            text.contains(line),
                            "Glass.ljos's dark line moved; fix run.sh"
                        );
                        text = text.replace(line, "readonly property bool dark: true");
                    }
                }
                if dark {
                    text = text.replace("MacOSTheme.dark = false", "MacOSTheme.dark = true");
                }
                std::fs::write(dir.path().join(file.file_name().unwrap()), text).unwrap();
            }
            for (name, entry) in &scenes {
                let r = Render {
                    dir: dir.path().to_owned(),
                    entry: entry.clone(),
                    size: Some((100, 75)),
                    scale: 1.0,
                    settle: 0,
                    out: dir.path().join(format!("{name}.png")),
                    example: Some("liquid-glass-reference".to_owned()),
                    now: None,
                    system_fonts: false,
                    network: false,
                    theme: None,
                    compat: Compat::Keep,
                    language: None,
                    fake_media: Default::default(),
                    without_window_colour: false,
                    color_scheme: None,
                    platform: None,
                    title_bar: None,
                };
                let mut notes = Notes::default();
                let result = r.render_under(&mut notes, HostPrefs::default());
                assert!(
                    result.is_ok() && notes.entry_compiles && notes.compile_errors.is_empty(),
                    "{name} (dark {dark}, tint {tint}): {result:?}, {:#}",
                    notes.json()
                );
            }
        }
    }

    /// A scene whose colour says whether its socket was refused as having
    /// no network, and a listener it connects to.
    fn socket_project() -> (tempfile::TempDir, std::net::TcpListener) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("ws://{}/", listener.local_addr().unwrap());
        let dir = project(&[(
            "Main.qml",
            &format!(
                "import QtQuick\nimport QtWebSockets\nRectangle {{ id: root; width: 40; height: 30; color: \"red\"\n  WebSocket {{ url: \"{url}\"; active: true\n    onErrorStringChanged: if (errorString.indexOf(\"no network\") >= 0) root.color = \"#00ff00\" }}\n}}\n"
            ),
        )]);
        (dir, listener)
    }

    #[test]
    fn without_network_a_socket_fails_as_having_none_and_connects_nowhere() {
        let (dir, listener) = socket_project();
        let (result, _, out) = render_on(dir.path(), "Main.qml", false);
        result.unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [0, 255, 0, 255]);
        assert_eq!(
            listener.accept().map(|_| ()).map_err(|e| e.kind()),
            Err(std::io::ErrorKind::WouldBlock),
            "no connection should reach the listener"
        );
    }

    #[test]
    fn with_network_a_socket_connects() {
        let (dir, listener) = socket_project();
        let (result, _, out) = render_on(dir.path(), "Main.qml", true);
        result.unwrap();
        assert!(
            listener.accept().is_ok(),
            "the socket should reach the listener"
        );
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [255, 0, 0, 255]);
    }

    #[test]
    fn sizes_are_width_by_height() {
        assert_eq!(parse_size("800x600"), Ok((800, 600)));
        assert!(parse_size("0x600").is_err());
        assert!(parse_size("800").is_err());
        assert!(parse_size("1.5x2").is_err());
    }

    #[test]
    fn a_project_is_drawn_on_white_at_the_size_asked_for() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle { width: 20; height: 10; color: \"red\" }\n",
        )]);
        let (result, notes, out) = render(dir.path(), "Main.qml");
        result.unwrap();
        assert_eq!((notes.files, notes.compiled), (1, 1));
        assert!(notes.entry_compiles);
        let bytes = std::fs::read(out).unwrap();
        let image = ljos_render::RgbaImage::from_png(&bytes).unwrap();
        assert_eq!((image.width, image.height), (40, 30));
        let at = |x: usize, y: usize| &image.data[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4];
        assert_eq!(at(5, 5), [255, 0, 0, 255]);
        assert_eq!(at(30, 20), [255, 255, 255, 255]);
    }

    #[test]
    fn a_root_window_that_leaves_its_size_unsaid_is_as_large_as_the_picture() {
        // A popup sized and centred from its parent is where a window
        // that has a size puts it; the window's content item is empty
        // unless the picture's size is told to the window.
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nimport QtQuick.Controls.Basic\nApplicationWindow {\n  visible: true\n  Rectangle { x: 0; y: 0; width: parent.width; height: parent.height; color: \"red\" }\n}\n",
        )]);
        let (result, _, out) = render(dir.path(), "Main.qml");
        result.unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        let at = |x: usize, y: usize| &image.data[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4];
        assert_eq!(at(35, 25), [255, 0, 0, 255]);
    }

    #[test]
    fn a_window_is_pictured_on_its_colour_unless_asked_for_its_items_alone() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nWindow {\n  visible: true\n  color: \"blue\"\n  Rectangle { width: 20; height: 10; color: \"red\" }\n}\n",
        )]);
        let (result, _, out) = render(dir.path(), "Main.qml");
        result.unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        let at = |x: usize, y: usize| image.data[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4].to_vec();
        assert_eq!(at(5, 5), [255, 0, 0, 255]);
        assert_eq!(at(30, 20), [0, 0, 255, 255]);

        let mut r = line(&[
            dir.path().to_str().unwrap(),
            "--out",
            "items.png",
            "--without-window-colour",
        ]);
        r.size = Some((40, 30));
        r.settle = 100;
        r.out = dir.path().join("items.png");
        r.render(&mut Notes::default()).unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(&r.out).unwrap()).unwrap();
        let at = |x: usize, y: usize| image.data[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4].to_vec();
        assert_eq!(at(5, 5), [255, 0, 0, 255]);
        assert_eq!(at(30, 20)[3], 0);
    }

    #[test]
    fn time_passes_on_a_virtual_clock() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle {\n  width: 40; height: 30; color: \"red\"\n  Timer { interval: 50; running: true; onTriggered: parent.color = \"blue\" }\n}\n",
        )]);
        let (result, _, out) = render(dir.path(), "Main.qml");
        result.unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(&image.data[..4], [0, 0, 255, 255]);
    }

    #[test]
    fn a_mistake_in_the_entry_is_the_error_and_other_files_are_counted() {
        let dir = project(&[
            ("Main.qml", "import QtQuick\nItem {\n  width: 20 +\n}\n"),
            ("Other.qml", "import QtQuick\nItem {}\n"),
        ]);
        let (result, notes, out) = render(dir.path(), "Main.qml");
        let error = result.unwrap_err().to_string();
        assert!(error.starts_with("Main.qml:"), "{error}");
        assert_eq!((notes.files, notes.compiled), (2, 1));
        assert!(!notes.entry_compiles);
        assert!(notes.compile_errors.contains_key("Main.qml"));
        assert!(!out.exists());
    }

    #[test]
    fn a_missing_entry_is_said_so() {
        let dir = project(&[("Other.qml", "import QtQuick\nItem {}\n")]);
        let (result, _, _) = render(dir.path(), "Main.qml");
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Main.qml is not in")
        );
    }

    #[derive(clap::Parser)]
    struct Line {
        #[command(flatten)]
        render: Render,
    }

    fn line(args: &[&str]) -> Render {
        use clap::Parser as _;
        Line::try_parse_from([&["ljos-render"], args].concat())
            .map(|l| l.render)
            .unwrap()
    }

    #[test]
    fn no_example_is_the_default_and_an_id_is_named() {
        assert_eq!(line(&["proj", "--out", "p.png"]).example, None);
        assert_eq!(
            line(&["proj", "--out", "p.png", "--example", "rssnews"]).example,
            Some("rssnews".to_owned())
        );
    }

    #[test]
    fn the_bundled_font_is_the_default() {
        assert!(!line(&["proj", "--out", "p.png"]).system_fonts);
        assert!(line(&["proj", "--out", "p.png", "--system-fonts"]).system_fonts);
    }

    #[test]
    fn now_is_an_rfc3339_time_or_nothing() {
        assert_eq!(line(&["proj", "--out", "p.png"]).now, None);
        assert_eq!(
            line(&["proj", "--out", "p.png", "--now", "2026-10-11T17:57:09Z"]).now,
            Some(1_791_741_429_000.0)
        );
        use clap::Parser as _;
        assert!(Line::try_parse_from(["r", "p", "--out", "o", "--now", "noon"]).is_err());
    }

    #[test]
    fn a_pinned_clock_is_what_the_script_reads() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle { width: 20; height: 10\n  color: new Date().getUTCFullYear() === 2026 ? \"green\" : \"red\" }\n",
        )]);
        let out = dir.path().join("out.png");
        let r = Render {
            dir: dir.path().to_owned(),
            entry: "Main.qml".to_owned(),
            size: Some((40, 30)),
            scale: 1.0,
            settle: 100,
            out: out.clone(),
            example: None,
            now: Some(1_791_741_429_000.0),
            system_fonts: false,
            network: false,
            without_window_colour: false,
            color_scheme: None,
            platform: None,
            title_bar: None,
            theme: None,
            compat: Compat::Keep,
            language: None,
            fake_media: Default::default(),
        };
        r.render(&mut Notes::default()).unwrap();
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        // "green" is #008000; "red" would have a full red channel.
        assert_eq!(&image.data[..4], [0, 128, 0, 255]);
    }

    /// `--platform` and `--title-bar` show a program as macOS lays it
    /// out on any machine: a band clear of the title bar, coloured by the
    /// system it was told.
    #[test]
    fn a_render_shows_the_program_as_another_system_lays_it_out() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\n\
             Rectangle {\n\
                 width: 40; height: 30; color: \"white\"\n\
                 Rectangle {\n\
                     y: parent.SafeArea.margins.top\n\
                     width: 40; height: 30 - y\n\
                     color: Qt.platform.os === \"osx\" ? \"green\" : \"red\"\n\
                 }\n\
             }\n",
        )]);
        let render = |platform: &str, title_bar: f64| {
            let out = dir.path().join(format!("{platform}.png"));
            let mut r = line(&["proj", "--out", "p.png"]);
            r.dir = dir.path().to_owned();
            r.size = Some((40, 30));
            r.settle = 100;
            r.out = out.clone();
            r.platform = Some(platform.to_owned());
            r.title_bar = Some(title_bar);
            r.render_under(&mut Notes::default(), HostPrefs::default())
                .unwrap();
            ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap()
        };
        let pixel = |image: &ljos_render::RgbaImage, y: usize| {
            let at = y * image.width as usize * 4;
            [image.data[at], image.data[at + 1], image.data[at + 2]]
        };
        let mac = render("osx", 10.0);
        assert_eq!(pixel(&mac, 5), [255, 255, 255], "under the title bar");
        assert_eq!(pixel(&mac, 20), [0, 128, 0], "clear of it, as on macOS");
        let linux = render("linux", 0.0);
        assert_eq!(pixel(&linux, 5), [255, 0, 0]);
    }

    #[test]
    fn an_example_without_a_backend_renders_as_before() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nRectangle { width: 20; height: 10; color: \"red\" }\n",
        )]);
        let out = dir.path().join("out.png");
        let r = Render {
            dir: dir.path().to_owned(),
            entry: "Main.qml".to_owned(),
            size: Some((40, 30)),
            scale: 1.0,
            settle: 100,
            out: out.clone(),
            example: Some("no-such-example".to_owned()),
            now: None,
            system_fonts: false,
            network: false,
            without_window_colour: false,
            color_scheme: None,
            platform: None,
            title_bar: None,
            theme: None,
            compat: Compat::Keep,
            language: None,
            fake_media: Default::default(),
        };
        let mut notes = Notes::default();
        r.render(&mut notes).unwrap();
        assert!(notes.entry_compiles);
        assert!(out.exists());
        // And nothing was registered for it.
        assert!(!ljos_gallery_backends::supported().contains(&"no-such-example"));
    }

    /// A backend type of the kind a gallery example registers: in no
    /// table of types, known only from its description.
    #[derive(Debug, Default, ljos_engine::LjosObject)]
    #[ljos(module = "Backends", name = "Gauge")]
    pub struct Gauge {
        #[ljos(notify)]
        pub level: i32,
    }

    #[test]
    fn a_registered_native_type_compiles_only_with_its_oracle() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nimport Backends\nItem {\n  Gauge { id: g; level: 3 }\n  property int seen: g.level\n}\n",
        )]);
        // The table of types does not know it: the entry does not compile.
        let mut notes = Notes::default();
        let plain = compile(
            dir.path(),
            "Main",
            &mut notes,
            EngineOracle::table_only(),
            Compat::Keep,
        );
        assert!(plain.is_err(), "compiled without the backend");
        assert!(!notes.entry_compiles);

        // Registered on an Engine, its description is enough.
        let engine = Engine::new();
        ljos_quick::register(&engine);
        engine.register_module(ljos_engine::module!("Backends" 1.0 => [Gauge]));
        let mut notes = Notes::default();
        compile(
            dir.path(),
            "Main",
            &mut notes,
            EngineOracle::from_engine(&engine),
            Compat::Keep,
        )
        .unwrap();
        assert!(notes.entry_compiles);
        assert!(
            notes.compile_errors.is_empty(),
            "{:?}",
            notes.compile_errors
        );
    }

    #[test]
    fn a_module_resource_is_drawn_from_the_address_its_build_gives_it() {
        let dir = project(&[
            (
                "CMakeLists.txt",
                "qt_add_qml_module(app URI Shapes QML_FILES Main.qml RESOURCES icons/red.svg)\n",
            ),
            (
                "icons/red.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"30\"><rect width=\"40\" height=\"30\" fill=\"#ff0000\"/></svg>",
            ),
            (
                "Main.qml",
                "import QtQuick\nImage { width: 40; height: 30; source: \"qrc:/qt/qml/Shapes/icons/red.svg\" }\n",
            ),
        ]);
        let (result, notes, out) = render(dir.path(), "Main.qml");
        result.unwrap();
        assert!(notes.said.is_empty(), "{:?}", notes.said);
        let image = ljos_render::RgbaImage::from_png(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(&image.data[(15 * 40 + 20) * 4..][..4], [255, 0, 0, 255]);
    }

    #[test]
    fn a_file_that_did_not_compile_is_said_to_be_that_not_missing() {
        let dir = project(&[
            (
                "Main.qml",
                "import QtQuick\nItem { Loader { source: \"Broken.qml\" } }\n",
            ),
            ("Broken.qml", "import QtQuick\nNoSuchType {}\n"),
        ]);
        let (result, notes, _) = render(dir.path(), "Main.qml");
        result.unwrap();
        let said: Vec<_> = notes.said.iter().map(|(t, _)| t.as_str()).collect();
        assert!(
            said.iter()
                .any(|t| t.contains("Broken.qml:2:1: ") && t.contains("is not a type")),
            "{said:?}"
        );
        assert!(said.iter().all(|t| !t.contains("No such file")), "{said:?}");
    }

    #[test]
    fn what_the_program_warns_of_is_counted() {
        let dir = project(&[(
            "Main.qml",
            "import QtQuick\nItem {\n  Component.onCompleted: { console.warn(\"twice\"); console.warn(\"twice\") }\n}\n",
        )]);
        let (result, notes, _) = render(dir.path(), "Main.qml");
        result.unwrap();
        assert_eq!(notes.said, vec![("twice".to_owned(), 2)]);
    }

    #[test]
    fn a_file_of_the_import_path_has_its_own_url() {
        let dir = project(&[
            (
                "app/Main.qml",
                "import QtQuick\nimport Parts\nItem { Badge {} }\n",
            ),
            ("shared/Parts/qmldir", "module Parts\nBadge 1.0 Badge.qml\n"),
            ("shared/Parts/Badge.qml", "import QtQuick\nItem {}\n"),
        ]);
        let app = dir.path().join("app").canonicalize().unwrap();
        let shared = dir.path().join("shared");
        let source = load_with(
            &app,
            std::slice::from_ref(&shared),
            &["Main".to_owned()],
            EngineOracle::table_only(),
        )
        .expect("the project loads");
        let badge = source
            .keys()
            .find(|key| key.ends_with("Badge"))
            .expect("the import path's file is compiled")
            .to_owned();
        let at = shared.join("Parts/Badge.qml").canonicalize().unwrap();
        assert_eq!(
            source.url_of(&badge, ljos_ir::Dialect::Qml),
            ljos_engine::file_url(&at)
        );
        // The project's own files stay under its base.
        assert_eq!(
            source.url_of("Main", ljos_ir::Dialect::Qml),
            ljos_engine::file_url(&app.join("Main.qml"))
        );
    }
}
