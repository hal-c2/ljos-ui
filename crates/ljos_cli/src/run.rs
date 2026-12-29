//! `ljos run`: opens a window on a `.ljos` or `.qml` file. With `--watch`
//! the project's files are watched and every save is applied to the running application
//! with its state kept (ARCHITECTURE.md §12.1); what each reload did goes
//! to stderr. `--mcp` serves the inspector of the running application to
//! MCP clients on this machine (§19.4, §19.7), with the capabilities it is
//! given by name, and `--top` shows where the time of each frame went.
//! `--headless` runs it all with no window and no display.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::{Context as _, bail};
use clap::Args;
use ljos::build::tier::Tier;
use ljos::dev::EngineOracle;
use ljos_compiler::{Alias, Aliases};
use ljos_design::theme::Theme;
use ljos_engine::{Engine, TypeDump};
use ljos_mcp_core::{Cap, CapSet};
use ljos_shell::{Exit, InspectorAccess, InspectorOptions, Report, Setup, SetupError, ShellConfig};

use crate::demand::{OnDemand, Say};
use crate::preview::Preview;
use crate::render::Compat;

/// The type dump a project keeps beside its entry.
const TYPES_FILE: &str = "ljostypes.json";

#[derive(Args)]
pub struct Run {
    /// The entry file, such as `ui/Main.ljos` (or a `.qml` file in Qt's
    /// QML). Its directory is the project, unless `--project` names
    /// another. A directory stands for its `Main.ljos` or `Main.qml`;
    /// without FILE that of `--project` is run, or of this directory.
    file: Option<PathBuf>,
    /// The project's directory, when the entry is below it rather than in
    /// it: a project whose entry is `MediaPlayer/Main.ljos` and whose other
    /// modules are directories beside it (`MediaControls/`), as Qt's
    /// launcher adds the application's directory to the import path.
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
    /// Watch the project's files and apply every save to the running
    /// application, keeping its state.
    #[arg(long)]
    watch: bool,
    /// Run the application as this tier runs it. For `device` and `panel`
    /// the window shows the screen the program would have, drawn as the
    /// tier draws it and held to what the tier has: as large as `--size` or
    /// as the root says, with the mouse as a finger, the wheel as a knob
    /// and Escape as a button. `app` and `full` run as with no `--tier`.
    #[arg(long, value_parser = crate::tier::parser(), value_name = "TIER")]
    tier: Option<Tier>,
    /// Import MODULE from DIR, whose `qmldir` names it, instead of from
    /// where the import path finds it: `--alias App.Media=mocks/Media`.
    /// May be given more than once. With `--watch` DIR is watched too, and
    /// an agent with `mutate` may switch the alias while the application
    /// runs (`app_alias`).
    #[arg(long, value_name = "MODULE=DIR", value_parser = parse_alias)]
    alias: Vec<Alias>,
    /// Read the roles of `Ljos.Design` (colours, spacing, type, motion)
    /// from FILE instead of from the `theme.json` nearest the entry, in
    /// its directory or one above it up to the project's. With
    /// `--watch` an edit of it sets the roles again and keeps the
    /// application's state.
    #[arg(long, value_name = "FILE")]
    theme: Option<PathBuf>,
    /// A picture the desktop shows for the application: its windows'
    /// icon, and the Dock's on macOS. Without it the desktop's own is
    /// shown.
    #[arg(long, value_name = "FILE")]
    icon: Option<PathBuf>,
    /// The window's size in logical pixels. Without it, a root that is a
    /// plain item opens at its own size, as `qml6` opens it, and 800x600
    /// for a side it leaves at 0.
    #[arg(long, value_parser = parse_size, value_name = "WxH")]
    size: Option<(f32, f32)>,
    /// Open no window and need no display: the application runs as it
    /// would in one, at `--size` or at the root's own size, until it quits.
    /// With `--mcp` an agent sees and drives it through the inspector
    /// (`app_screenshot` is its picture); with `--watch` saves are applied
    /// to it. Every `Window` is an item of the root's scene.
    #[arg(long)]
    headless: bool,
    /// End the run when standard input closes. For a program that starts
    /// the application as its own child and keeps the other end of a pipe:
    /// the system closes that end when the program ends in any way, also
    /// when it is killed and can tell nobody. What comes through the pipe
    /// is ignored. The application quits as it does on `Qt.quit()`.
    #[arg(long)]
    quit_with_stdin: bool,
    /// Keep a `--headless` run going when the program that started it ends,
    /// which otherwise ends it too: nobody can see or close a run without a
    /// window that was left behind.
    #[arg(long, requires = "headless")]
    outlive_parent: bool,
    /// Serve the running application to MCP clients on this machine, so
    /// that an agent can look at it and, if you say so, act on it. Each
    /// capability is granted by name: `--mcp=inspect,input,mutate,eval`.
    /// `inspect` reads (outline, objects, properties, a picture, the log,
    /// the frame times); `input` clicks, types, presses, scrolls, touches
    /// and moves a virtual clock; `mutate` assigns properties, calls
    /// methods and asks for a reload; `eval` runs script in the context of
    /// an object and is never implied by another capability; `app` serves
    /// the tools and resources the application offers itself (`Ljos.Mcp`),
    /// and may be named alone, to serve only those. `--mcp` alone
    /// means `--mcp=inspect`. The server listens on a loopback port of the
    /// system's choosing. The address is printed to stderr; it and the
    /// token a client must show are written to `target/ljos/mcp-<pid>.json`
    /// (readable by you alone, removed when the window closes or on
    /// SIGINT or SIGTERM). The token itself is never printed.
    #[arg(
        long,
        value_name = "CAPS",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "inspect",
        value_parser = parse_caps
    )]
    mcp: Option<CapSet>,
    /// With `--mcp`: mask the value of every editable field in what a
    /// client is told and shown, not only of password fields. `app_eval`
    /// is refused then, because a script reads values around the mask.
    #[arg(long, requires = "mcp")]
    mcp_redact: bool,
    /// With `--mcp`: listen on this address instead of a loopback port,
    /// such as `127.0.0.1:7600`. An address that is not this machine's
    /// also needs `--mcp-insecure-lan`.
    #[arg(
        long,
        requires = "mcp",
        value_name = "ADDR",
        conflicts_with = "mcp_socket"
    )]
    mcp_bind: Option<SocketAddr>,
    /// With `--mcp-bind` on an address beyond this machine: accept that
    /// anyone on the network who gets the token can drive the application.
    #[arg(long, requires = "mcp_bind")]
    mcp_insecure_lan: bool,
    /// With `--mcp`: listen on a Unix socket only you can open, instead
    /// of a port. The path may have at most 107 bytes on Linux (103 on
    /// macOS); a longer one is refused, never moved.
    #[arg(long, requires = "mcp", value_name = "PATH", value_parser = socket_path)]
    mcp_socket: Option<PathBuf>,
    /// With `--mcp`: answer a client this many calls a second, from 1 to
    /// 1000, instead of 20. For a program that starts the application as
    /// its own child and drives it as part of its own interface (a live
    /// preview, a test harness), which makes a few calls for each thing a
    /// person does. It grants no capability; the token file states it.
    #[arg(long, requires = "mcp", value_name = "N", value_parser = calls_per_second)]
    mcp_rate: Option<u32>,
    /// Show the `top` overlay: the time of the last frame by lane and by
    /// owner. It is updated by the frames the application runs and keeps
    /// none coming.
    #[arg(long)]
    top: bool,
    /// A gallery example id (of `corpus/examples.json`) whose native
    /// backends to register on the Engine before the project is compiled
    /// and loaded, as `ljos render --example` does, so that an example
    /// whose types are not QML can be run whole. Without it, nothing is
    /// registered. With `--watch` the types are registered too, but a
    /// save is recompiled against the table of types alone, which does
    /// not know them.
    #[arg(long, value_name = "ID")]
    example: Option<String>,
    /// The type dump that describes the project's native types. Without
    /// it, `ljostypes.json` in the project's directory is read if it is
    /// there, and nothing is looked for anywhere else. Every type it
    /// describes that no Rust code provides stands in with the members it
    /// declares, its methods doing nothing, and the run says which; what
    /// such a type attaches is not made, and the run says that too. A
    /// file that cannot be read, or describes a type on a base nothing
    /// has, stops the run. It is read once: `--watch` does not follow it.
    #[arg(long, value_name = "FILE", conflicts_with = "example")]
    types: Option<PathBuf>,
    /// `lower`: each file in Qt's QML is lowered to Ljós's API
    /// (`Ljos.Ui`) as it loads, as `ljos migrate` would write it and as
    /// `ljos render --compat lower` renders it; a file the pass cannot
    /// lower whole runs as it is written. With `--watch` each save is
    /// lowered as the first load was.
    #[arg(long, value_enum, default_value_t = Compat::Keep)]
    compat: Compat,
    /// Let the application's scripts read the files under DIR with
    /// `fetch("file:///…")`, GET and HEAD: `--allow-read=mail`. May be
    /// given more than once. Alone, it lets them read any file. Without it
    /// a script reads only the program's own files (docs/DIALECT.md §4.19).
    /// A relative DIR is of the directory the run is started in.
    #[arg(
        long,
        value_name = "DIR",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = ANY_DIR,
        value_parser = grant_dir
    )]
    allow_read: Vec<PathBuf>,
    /// Let the application's scripts write and remove the files under DIR
    /// with `fetch`, PUT and DELETE, as `--allow-read` lets them read.
    /// Writing does not let them read.
    #[arg(
        long,
        value_name = "DIR",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = ANY_DIR,
        value_parser = grant_dir
    )]
    allow_write: Vec<PathBuf>,
    /// Open the application at a link (`--open demo://users/3`), which
    /// goes to the `Router` whose `scheme` or `hosts` take it, as a link
    /// the system opens later does. May be given more than once. The
    /// `.desktop` file's `Exec=ljos run app.qml --open %u` passes it.
    #[arg(long, value_name = "URL")]
    open: Vec<String>,
    /// Run as the one instance of the desktop entry ID
    /// (`org.example.Notes`): a later `ljos run` with the same ID hands its
    /// `--open` links to the first over the session bus and exits. Linux
    /// only; elsewhere, the BSDs included, every process runs.
    #[arg(long, value_name = "ID", value_parser = desktop_entry_id)]
    single_instance: Option<String>,
    /// What the application is given after `--`, in `Application.arguments`
    /// after the program and the entry file. `-style NAME` among them
    /// chooses the controls style before `QT_QUICK_CONTROLS_STYLE` and the
    /// configuration file do, and is taken out, as Qt takes it out.
    #[arg(last = true, value_name = "ARGS")]
    args: Vec<String>,
    #[command(flatten)]
    fake_media: crate::fake_media::FakeMedia,
}

/// The program as it was started, which a command line begins with.
pub(crate) fn program() -> String {
    std::env::args().next().unwrap_or_else(|| "ljos".to_owned())
}

/// What `--mcp` may grant. `fs` and `run` belong to the authoring server
/// (`ljos mcp`), not to a running application, so they are refused here
/// and not silently left out. `inspect` has to be named with anything
/// else but `app`: the references every other tool takes come from it,
/// and the application's own tools take none.
pub(crate) fn parse_caps(text: &str) -> Result<CapSet, String> {
    let caps = CapSet::parse_list(text).map_err(|e| e.to_string())?;
    let apart: Vec<String> = caps
        .iter()
        .filter(|c| matches!(c, Cap::Fs | Cap::Run))
        .map(|c| c.to_string())
        .collect();
    if !apart.is_empty() {
        return Err(format!(
            "{} belong to the authoring server (`ljos mcp`), not to a running application. \
             Use --mcp=inspect,input,mutate,eval,app, naming each capability to grant",
            apart.join(", ")
        ));
    }
    if !caps.contains(Cap::Inspect) && caps != CapSet::of([Cap::App]) {
        return Err(
            "`inspect` has to be named: the other tools take the references it \
             gives. Use --mcp or --mcp=inspect,input,mutate,eval"
                .to_owned(),
        );
    }
    Ok(caps)
}

/// What a run was asked to show a developer or an agent besides the
/// application itself.
#[derive(Clone, Debug)]
struct Tools {
    top: bool,
    inspector: Option<(InspectorOptions, InspectorAccess)>,
}

impl Tools {
    /// The log goes to the terminal, and to the inspector when there is
    /// one. Before the root is made, so that nothing it logs is missed.
    fn start(self, setup: &mut Setup<'_, ()>) -> Result<(), SetupError> {
        log_to_stderr(setup.engine());
        if self.top {
            setup.show_top();
        }
        if let Some((options, access)) = self.inspector {
            let granted = access
                .caps
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(",");
            // The handler above writes the log already; the inspector
            // only keeps it.
            let at = setup.serve_inspector_as(options, access, |_| {})?;
            // Said loudly and apart from the line below: it is the one
            // thing in the start that can hand the application to others.
            if let Some(warning) = &at.warning {
                crate::stderr::line(&format!("ljos: WARNING: {warning}"));
            }
            crate::stderr::line(&format!(
                "ljos: inspector (--mcp={granted}) at {}, token in {}",
                at.url,
                at.token_file.display()
            ));
        }
        Ok(())
    }
}

/// `MODULE=DIR`, refused unless DIR describes MODULE.
pub(crate) fn parse_alias(text: &str) -> Result<Alias, String> {
    Alias::parse(text).map_err(|e| e.to_string())
}

/// The theme the application starts with: `named`, or the nearest
/// `theme.json` from the entry `main` up to the `project` directory
/// ([`ljos_design::theme::find`]) when there is one.
pub(crate) fn read_theme(
    named: Option<&Path>,
    main: &Path,
    project: &Path,
) -> anyhow::Result<Option<Theme>> {
    let found = || ljos_design::theme::find(main.parent().unwrap_or(project), project);
    let Some(path) = named.map(Path::to_owned).or_else(found) else {
        return Ok(None);
    };
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("the theme {}", path.display()))?;
    ljos_design::theme::parse(&path.display().to_string(), &text)
        .map(Some)
        .map_err(theme_refused)
}

/// Every reason a theme was refused, one line each.
pub(crate) fn theme_refused(errors: Vec<ljos_design::theme::ThemeError>) -> anyhow::Error {
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
    anyhow::anyhow!("{}", lines.join("\n"))
}

pub(crate) fn parse_size(text: &str) -> Result<(f32, f32), String> {
    let wrong = || format!("{text:?} is not a size such as 800x600");
    let (w, h) = text.split_once(['x', 'X']).ok_or_else(wrong)?;
    let side = |s: &str| {
        s.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 1.0)
            .ok_or_else(wrong)
    };
    Ok((side(w)?, side(h)?))
}

/// The project's directory `project` and the key of the entry file in it.
fn entry_in(file: &Path, project: &Path) -> anyhow::Result<(PathBuf, String)> {
    let (_, name) = entry(file)?;
    let path = file
        .canonicalize()
        .with_context(|| format!("{}", file.display()))?;
    let dir = project
        .canonicalize()
        .with_context(|| format!("{}", project.display()))?;
    let Ok(below) = path.parent().unwrap_or(&path).strip_prefix(&dir) else {
        bail!("{} is not in {}", file.display(), project.display());
    };
    let mut key = String::new();
    for part in below.components() {
        let Some(part) = part.as_os_str().to_str() else {
            bail!("{} is not a path a key can name", below.display());
        };
        key.push_str(part);
        key.push('/');
    }
    key.push_str(&name);
    Ok((dir, key))
}

/// The project's directory and the entry file's key in it.
fn entry(file: &Path) -> anyhow::Result<(PathBuf, String)> {
    let path = file
        .canonicalize()
        .with_context(|| format!("{}", file.display()))?;
    let key = path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(ljos_ir::files::split)
        .map(|(stem, _)| stem)
        .filter(|_| path.is_file());
    match (path.parent(), key) {
        (Some(dir), Some(key)) => Ok((dir.to_owned(), key.to_owned())),
        _ => bail!("{} is not a `.qml` or `.ljos` file", file.display()),
    }
}

/// The program's own `qtquickcontrols2.conf`, beside its entry `key` or at
/// the top of `dir`, when the environment names no configuration file: the
/// file a build of the program compiles in and reads, which `ljos run`
/// reads in its place ([`ljos_compiler::conf_file`]). `None` when the
/// environment names one, which is read as it is, or the program has none.
fn own_conf(dir: &Path, key: &str) -> Option<String> {
    let named = std::env::var_os("QT_QUICK_CONTROLS_CONF").is_some_and(|path| !path.is_empty());
    if named {
        return None;
    }
    let own = ljos_compiler::app_conf(&[dir], key);
    ljos_compiler::conf_file(|name| std::env::var(name).ok(), own.as_deref())
}

/// The file a run reads its native types from: the one named, else the
/// project directory's if it has one.
pub(crate) fn types_file(named: Option<&Path>, dir: &Path) -> Option<(PathBuf, String)> {
    if let Some(named) = named {
        return Some((named.to_owned(), named.display().to_string()));
    }
    let found = dir.join(TYPES_FILE);
    found.is_file().then(|| (found, TYPES_FILE.to_owned()))
}

/// What `file` says, and the name to call it by when saying anything of it.
pub(crate) fn read_types(
    file: Option<(PathBuf, String)>,
) -> anyhow::Result<Option<(TypeDump, String)>> {
    let Some((path, label)) = file else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(&path).with_context(|| label.clone())?;
    let dump = TypeDump::from_json(&text).with_context(|| label.clone())?;
    Ok(Some((dump, label)))
}

/// Makes the dump's types the Engine has none of, and says which they are:
/// what such a run shows of them is not what the application does.
pub(crate) fn stand_in(
    engine: &Engine,
    types: Option<&(TypeDump, String)>,
) -> Result<(), SetupError> {
    let Some((dump, label)) = types else {
        return Ok(());
    };
    let standing = engine
        .register_stand_ins(dump)
        .map_err(|e| format!("{label}: {e}"))?;
    if !standing.types.is_empty() {
        crate::stderr::line(&format!(
            "ljos: {label}: {} stand in: no Rust code provides them",
            standing.types.join(", ")
        ));
    }
    for (name, attached) in &standing.attaching {
        crate::stderr::line(&format!(
            "ljos: {label}: {name} attaches {attached}, which does not stand in"
        ));
    }
    Ok(())
}

/// What the compiler is told of the dump's types: they are checked as a
/// build that has the application's Rust checks them.
pub(crate) fn oracle_for_types((dump, label): &(TypeDump, String)) -> anyhow::Result<EngineOracle> {
    let engine = Engine::new();
    ljos_quick::register(&engine);
    ljos_controls::register(&engine);
    ljos_styles::register(&engine);
    ljos_media::register(&engine);
    crate::render::register_modules(&engine);
    EngineOracle::from_dump(dump, &engine).with_context(|| label.clone())
}

/// The project of a run that does not watch, as a program loads it: the
/// entry is compiled now, and each other file when the program first
/// makes an object of it, which tells `say` its warnings then. A file the
/// entry never reaches is not compiled and says nothing. A file with a
/// mistake is said to be one to whatever makes an object of it, so only
/// the entry's own mistake stops the run. With an example, its registered
/// backends are types of the project too (see `ljos render --example`),
/// and so are a type dump's types.
fn compile(
    dir: &Path,
    key: &str,
    example: Option<&str>,
    types: Option<&(TypeDump, String)>,
    aliases: &Aliases,
    compat: Compat,
    say: Say,
) -> anyhow::Result<OnDemand<EngineOracle>> {
    let oracle = match (example, types) {
        (Some(id), _) => crate::render::oracle_for_example(id),
        (None, Some(types)) => oracle_for_types(types)?,
        (None, None) => crate::render::oracle_for_modules(),
    };
    OnDemand::open(dir, key, aliases, oracle, compat == Compat::Lower, say)
}

/// What the compile thread made; its panic goes on here.
fn compiled(
    thread: std::thread::JoinHandle<anyhow::Result<OnDemand<EngineOracle>>>,
) -> anyhow::Result<OnDemand<EngineOracle>> {
    thread
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// One line for the developer's terminal about what the watcher brought.
pub fn describe(report: &Report) -> String {
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    match report {
        Report::Reloaded(s) => {
            let mut line = format!(
                "reloaded in {:.1} ms (compile {:.1} ms, apply {:.1} ms): {} kept, {} new, {} made again",
                ms(s.build + s.apply),
                ms(s.build),
                ms(s.apply),
                s.kept,
                s.fresh,
                s.remounted
            );
            if let Some(shown) = s.shown {
                line.push_str(&format!("; shown {:.1} ms after the save", ms(shown)));
            }
            for w in &s.warnings {
                line.push_str(&format!("\n  {w}"));
            }
            line
        }
        Report::Failed { fault, more: 0 } => format!("reload failed: {fault}"),
        Report::Failed { fault, more } => {
            format!("reload failed: {fault} (and {more} more)")
        }
        Report::Cleared => "the files are what runs again".to_owned(),
        Report::Unchanged => "the files read again were as they were".to_owned(),
        Report::Theme { generation, apply } => format!(
            "the theme was set again in {:.1} ms (generation {generation}); nothing was made again",
            ms(*apply)
        ),
        Report::Pictures { shown: 1 } => "1 image shows the saved picture".to_owned(),
        Report::Pictures { shown } => format!("{shown} images show the saved pictures"),
        Report::DataFiles { readers: 1 } => "1 model reads its saved file again".to_owned(),
        Report::DataFiles { readers } => format!("{readers} models read their saved files again"),
        // One line each, as a run that does not watch tells them.
        Report::Warnings(warnings) => warnings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\nljos: "),
    }
}

/// What the application logs (`console.log`, the engine's warnings) goes
/// to the terminal, as a developer expects of a run from one, and as an
/// application on the facade writes it by default.
fn log_to_stderr(engine: &Engine) {
    engine.set_log_handler(ljos_engine::log_to_stderr);
}

/// What a bare `--allow-read` or `--allow-write` stands for: a NUL, which
/// no argument on a command line can hold, so only the bare flag is it.
const ANY_DIR: &str = "\0";

/// A desktop entry's name that is also a session-bus name, as D-Bus
/// activation needs: two or more elements of letters, digits, `_` and
/// `-`, none starting with a digit.
fn desktop_entry_id(value: &str) -> Result<String, String> {
    let elements: Vec<&str> = value.split('.').collect();
    let good = elements.len() >= 2
        && value.len() <= 255
        && elements.iter().all(|e| {
            !e.is_empty()
                && !e.starts_with(|c: char| c.is_ascii_digit())
                && e.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
    if good {
        Ok(value.to_owned())
    } else {
        Err(format!(
            "`{value}` is not a desktop entry name such as `org.example.Notes`"
        ))
    }
}

/// A directory `--allow-read=` or `--allow-write=` names. An empty one is
/// refused: an empty `$DIR` in a script that starts the run would
/// otherwise let it reach every file, as the bare flag does.
fn grant_dir(value: &str) -> Result<PathBuf, String> {
    match value {
        ANY_DIR => Ok(PathBuf::new()),
        "" => Err("a directory is needed after `=`; without `=` the flag lets any file".to_owned()),
        dir => Ok(PathBuf::from(dir)),
    }
}

/// Lets the scripts of the application on `engine` read and write where
/// the command said.
fn allow_files(engine: &Engine, grants: &[(ljos_platform::FileAccess, ljos_platform::FileScope)]) {
    let platform = ljos_platform::Platform::of(engine);
    for (access, scope) in grants {
        platform.allow_files(*access, scope.clone());
    }
}

/// The style `-style NAME`, `-style=NAME` or `--style NAME` among a
/// program's arguments names, the last if it is named twice, and the
/// arguments without it.
fn style_argument(args: &[String]) -> (Option<String>, Vec<String>) {
    let (mut style, mut rest) = (None, Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if let Some(name) = ["-style=", "--style="]
            .iter()
            .find_map(|p| arg.strip_prefix(p))
        {
            style = Some(name.to_owned());
        } else if arg == "-style" || arg == "--style" {
            match args.next() {
                Some(name) => style = Some(name.clone()),
                None => rest.push(arg.clone()),
            }
        } else {
            rest.push(arg.clone());
        }
    }
    (style, rest)
}

/// Refuses a rate the inspector does not answer at before a window opens.
pub(crate) fn calls_per_second(text: &str) -> Result<u32, String> {
    ljos_mcp_core::parse_calls_per_second(text).map_err(|e| e.to_string())
}

/// Refuses a socket path the system cannot bind before a window opens,
/// with the words of the inspector's own refusal.
fn socket_path(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(text);
    ljos_mcp_core::check_socket_path(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Runs the application in a window, or with `headless` in none.
fn launch(
    headless: bool,
    config: ShellConfig,
    setup: impl FnOnce(&mut Setup<'_, ()>) -> Result<ljos_engine::ObjectId, SetupError> + 'static,
) -> Result<Exit, ljos_shell::ShellError> {
    if headless {
        ljos_shell::run_headless(config, setup)
    } else {
        ljos_shell::run(config, setup)
    }
}

/// How long an application that was told to quit because whoever started
/// it is gone has to do so. Nobody is left to end one that hangs.
const QUIT_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// What ends the run along with whoever started it.
struct Starter {
    /// `--quit-with-stdin`.
    input: bool,
    /// A headless run's parent, unless it was told to outlive it.
    parent: Option<crate::parent::Parent>,
}

impl Starter {
    /// Quits the application when the starter goes. The threads sleep in
    /// the system until then: the run stays at no work at all.
    fn follow(self, setup: &mut Setup<'_, ()>) -> Result<(), SetupError> {
        if !self.input && self.parent.is_none() {
            return Ok(());
        }
        setup.on_message(|engine, ()| engine.request_quit());
        if self.input {
            quit_after(setup, "ljos-stdin", "standard input closed", || {
                let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
            })?;
        }
        if let Some(parent) = self.parent {
            quit_after(setup, "ljos-parent", "the parent process ended", || {
                parent.wait();
            })?;
        }
        Ok(())
    }
}

/// A thread that asks the application to quit when `until` returns.
fn quit_after(
    setup: &mut Setup<'_, ()>,
    name: &str,
    what: &'static str,
    until: impl FnOnce() + Send + 'static,
) -> Result<(), SetupError> {
    let ui = setup.handle();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            until();
            // A full inbox means an application too busy to read it; the
            // grace below ends that one too.
            let _ = ui.send(());
            std::thread::sleep(QUIT_GRACE);
            crate::stderr::line(&format!("ljos: {what} and the application did not quit"));
            std::process::exit(1);
        })?;
    Ok(())
}

impl Run {
    /// `Application.arguments`: as `qml6 FILE ARGS` gives them, the
    /// program, the file as it was given and the rest; `run`, its options
    /// and the `--` are left out, as qml6 leaves out its own options.
    fn arguments(&self) -> Vec<String> {
        std::iter::once(program())
            .chain(self.file.iter().map(|file| file.display().to_string()))
            .chain(style_argument(&self.args).1)
            .collect()
    }

    /// The entry file: the one named, or the `Main` of the directory
    /// named, of `--project`'s, or of the one the command runs in.
    fn entry_file(&self) -> anyhow::Result<PathBuf> {
        let dir = match (&self.file, &self.project) {
            (Some(file), _) if !file.is_dir() => return Ok(file.clone()),
            (Some(dir), _) | (None, Some(dir)) => dir.as_path(),
            (None, None) => Path::new(""),
        };
        ["Main.ljos", "Main.qml"]
            .into_iter()
            .map(|main| dir.join(main))
            .find(|main| main.is_file())
            .with_context(|| {
                let dir = if dir.as_os_str().is_empty() {
                    "this directory".into()
                } else {
                    dir.display().to_string()
                };
                format!("{dir} has no Main.ljos or Main.qml: name the file to run")
            })
    }

    /// That there is something to run `--tier` on, which follows the other
    /// options.
    fn tier_can_run(&self) -> anyhow::Result<()> {
        match self.tier {
            None | Some(Tier::App | Tier::Full) => Ok(()),
            Some(tier @ (Tier::Device | Tier::Panel)) => crate::preview::refuse(
                tier,
                &[
                    ("--watch", self.watch),
                    ("--example", self.example.is_some()),
                    ("--types", self.types.is_some()),
                    ("--alias", !self.alias.is_empty()),
                    ("--theme", self.theme.is_some()),
                    ("--open", !self.open.is_empty()),
                    ("--allow-read", !self.allow_read.is_empty()),
                    ("--allow-write", !self.allow_write.is_empty()),
                    ("--compat lower", self.compat == Compat::Lower),
                    ("--fake-media-devices", self.fake_media.is_named()),
                    ("What follows --", !self.args.is_empty()),
                ],
            ),
            Some(tier) => bail!("the \"{tier}\" tier is not built yet"),
        }
    }

    /// What `--allow-read` and `--allow-write` let the scripts do, each
    /// directory made absolute now, so what is let stays where the command
    /// said whatever directory the process is in later.
    fn file_grants(&self) -> Vec<(ljos_platform::FileAccess, ljos_platform::FileScope)> {
        let scope = |dir: &PathBuf| {
            if dir.as_os_str().is_empty() {
                ljos_platform::FileScope::Anywhere
            } else {
                ljos_platform::FileScope::Under(
                    std::path::absolute(dir).unwrap_or_else(|_| dir.clone()),
                )
            }
        };
        let read = self
            .allow_read
            .iter()
            .map(|dir| (ljos_platform::FileAccess::Read, scope(dir)));
        let write = self
            .allow_write
            .iter()
            .map(|dir| (ljos_platform::FileAccess::Write, scope(dir)));
        read.chain(write).collect()
    }

    pub fn run(mut self) -> anyhow::Result<Exit> {
        self.tier_can_run()?;
        let file = self.entry_file()?;
        let (dir, key) = match &self.project {
            Some(project) => entry_in(&file, project)?,
            None => entry(&file)?,
        };
        if let Some(style) = style_argument(&self.args).0 {
            // The compiler reads the variable, here and on every save
            // `--watch` applies; `-style` comes before it, as in Qt.
            // SAFETY: no other thread runs yet: the font reader starts
            // below and the stderr writer at the first line written.
            unsafe { std::env::set_var("QT_QUICK_CONTROLS_STYLE", style) };
        }
        if let Some(conf) = own_conf(&dir, &key) {
            // The compiler reads the file the variable names for the
            // style, here and on every save `--watch` applies, and the
            // controls for each style's settings as the program starts.
            // SAFETY: as for the style, before any other thread runs.
            unsafe { std::env::set_var("QT_QUICK_CONTROLS_CONF", conf) };
        }
        // While the project is compiled. It chooses the graphics drivers,
        // which sets their variables, before it starts the font reader.
        ljos_shell::read_system_fonts_early();
        // The entry's file under its own extension (docs/DIALECT.md §4.23).
        let entry_file = ljos_ir::files::Dialect::of(&file.to_string_lossy())
            .unwrap_or_default()
            .file_name(&key);
        // As the application is told it was opened.
        self.file = Some(file);
        if self.mcp.is_some() {
            crate::script_cost::register(&dir);
        }
        let config = ShellConfig::new(entry_file.clone());
        let config = match self.size {
            Some((w, h)) => config.with_size(w, h),
            None => config.root_sized(),
        };
        let mut config = config.opened_at(self.open.iter().cloned());
        if let Some(id) = &self.single_instance {
            config = config.single_instance(id.clone());
        }
        let tools = Tools {
            top: self.top,
            inspector: match self.mcp {
                // Below the directory `ljos` was started in, where a
                // client started in the same place looks, or `LJOS_MCP_DIR`
                // for one that knows where to.
                Some(caps) => Some((
                    InspectorOptions {
                        redact_all: self.mcp_redact,
                        ..InspectorOptions::below(match std::env::var_os("LJOS_MCP_DIR") {
                            Some(dir) => PathBuf::from(dir),
                            None => std::env::current_dir().context("the working directory")?,
                        })
                    },
                    InspectorAccess {
                        caps,
                        bind: self.mcp_bind,
                        socket: self.mcp_socket.clone(),
                        insecure_lan: self.mcp_insecure_lan,
                        // This process is the application's: a signal
                        // must not leave a token file naming a dead port.
                        clean_up_on_signals: true,
                        calls_per_second: self
                            .mcp_rate
                            .unwrap_or(ljos_mcp_core::DEFAULT_CALLS_PER_SECOND),
                    },
                )),
                None => None,
            },
        };
        let example = self.example.clone();
        let aliases: Aliases = self.alias.iter().cloned().collect();
        let arguments = self.arguments();
        let grants = self.file_grants();
        let headless = self.headless;
        let starter = Starter {
            input: self.quit_with_stdin,
            parent: (headless && !self.outlive_parent)
                .then(crate::parent::Parent::of_this_process)
                .flatten(),
        };
        let icon = self.icon.as_deref().map(|path| {
            let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
            ljos_engine::file_url(&path)
        });
        let theme = self.theme.clone();
        let compat = self.compat;
        let fake_media = self.fake_media;
        // An example's types are its backends'; a file beside it says nothing.
        let types = match (&self.example, &self.types) {
            (Some(_), _) => None,
            (None, named) => read_types(types_file(named.as_deref(), &dir))?,
        };
        if let Some(tier @ (Tier::Device | Tier::Panel)) = self.tier {
            // Before a window opens, as a file that does not compile.
            let preview = Preview::compile(&dir, &key, tier, self.size, crate::stderr::line)?;
            return Ok(launch(headless, config, move |setup| {
                starter.follow(setup)?;
                tools.start(setup)?;
                if let Some(icon) = &icon {
                    ljos::window::load_application_icon(setup.engine(), icon);
                }
                preview
                    .show(setup.engine())
                    .map_err(|e| format!("{e:#}").into())
            })?);
        }
        if self.watch {
            let main = dir.join(&entry_file);
            let project = self.project.is_some().then(|| dir.clone());
            let resources = dir.clone();
            Ok(launch(headless, config, move |setup| {
                starter.follow(setup)?;
                // Every module qml6 would have; databases where Qt keeps them.
                crate::render::register_modules(setup.engine());
                fake_media.install(setup.engine());
                crate::render::register_example(setup.engine(), example.as_deref());
                stand_in(setup.engine(), types.as_ref())?;
                tools.start(setup)?;
                if let Some(icon) = &icon {
                    ljos::window::load_application_icon(setup.engine(), icon);
                }
                allow_files(setup.engine(), &grants);
                ljos_controls::set_application_arguments(setup.engine(), arguments);
                // As the program is built with them; a save of one is
                // shown again like a save of any picture.
                crate::render::stage_resources(setup.engine(), &resources);
                crate::render::load_catalogues(
                    setup.engine(),
                    main.parent().unwrap_or(&resources),
                    &mut |line| crate::stderr::line(line),
                );
                setup.on_reload(|report| {
                    crate::stderr::line(&format!("ljos: {}", describe(report)))
                });
                // The compiler knows what the engine was given above.
                let oracle = ljos::dev::EngineOracle::from_engine(setup.engine());
                setup.set_aliases(aliases);
                setup.set_compat(compat == Compat::Lower);
                if let Some(theme) = theme {
                    setup.set_theme_file(theme);
                }
                let root = setup.watch_with(
                    &main,
                    project.as_deref(),
                    crate::render::example_properties(example.as_deref()),
                    oracle,
                )?;
                // A project that does not compile opens all the same: the
                // window says why, and so does the terminal.
                if let Some(fault) = setup.engine().last_reload_error() {
                    crate::stderr::line(&format!("ljos: {fault}"));
                }
                crate::stderr::line(&format!("ljos: watching {}", dir.display()));
                Ok(root)
            })?)
        } else {
            // The project compiles while the window system and the drivers
            // start. It still stops the run before a window opens: windows
            // open after `setup`, which waits for it.
            // A theme that cannot be read stops the run as a file that does
            // not compile does; without --watch there is no overlay to say
            // so in.
            let theme = read_theme(theme.as_deref(), &dir.join(&entry_file), &dir)?;
            let stop = Arc::new(AtomicBool::new(false));
            let compiling = {
                let (dir, key, example) = (dir.clone(), key.clone(), example.clone());
                let types = types.clone();
                let aliases = aliases.clone();
                let stop = Arc::clone(&stop);
                std::thread::Builder::new()
                    .name("ljos-compile".into())
                    .spawn(move || {
                        let source = compile(
                            &dir,
                            &key,
                            example.as_deref(),
                            types.as_ref(),
                            &aliases,
                            compat,
                            Box::new(crate::stderr::line),
                        )?;
                        source.compile_ahead(&key, &stop);
                        Ok(source)
                    })
                    .context("a thread to compile on")?
            };
            let compiling = Rc::new(RefCell::new(Some(compiling)));
            let failed = Rc::new(RefCell::new(None));
            let (waiting, failing) = (Rc::clone(&compiling), Rc::clone(&failed));
            let ran = launch(headless, config, move |setup| {
                stop.store(true, Ordering::Relaxed);
                let source = match waiting.borrow_mut().take().map(compiled) {
                    Some(Ok(source)) => source,
                    Some(Err(error)) => {
                        *failing.borrow_mut() = Some(error);
                        return Err("the project did not compile".into());
                    }
                    None => unreachable!("setup runs once"),
                };
                starter.follow(setup)?;
                // Every module qml6 would have; databases where Qt keeps them.
                crate::render::register_modules(setup.engine());
                fake_media.install(setup.engine());
                crate::render::register_example(setup.engine(), example.as_deref());
                stand_in(setup.engine(), types.as_ref())?;
                tools.start(setup)?;
                let engine = setup.engine();
                // Before the root is made, so nothing binds to the module's
                // own roles first.
                if let Err(errors) = ljos_design_qml::theme::apply(engine, theme.as_ref()) {
                    *failing.borrow_mut() = Some(theme_refused(errors));
                    return Err("the theme was refused".into());
                }
                if let Some(icon) = &icon {
                    ljos::window::load_application_icon(engine, icon);
                }
                allow_files(engine, &grants);
                ljos_controls::set_application_arguments(engine, arguments);
                crate::render::stage(engine, &source.resources());
                crate::render::mount(engine, &source.resource_dirs());
                let main = dir.join(&entry_file);
                crate::render::load_catalogues(
                    engine,
                    main.parent().unwrap_or(&dir),
                    &mut |line| crate::stderr::line(line),
                );
                engine.set_component_source(source);
                // Read when the first text is made; most programs make none.
                ljos::dev::install_text_compiler(engine, &[dir.as_path()]);
                let root = engine
                    .create_from_url(
                        &key,
                        None,
                        crate::render::example_properties(example.as_deref()),
                    )
                    .map_err(|e| e.to_string())?;
                crate::render::launch_example(engine, root, example.as_deref());
                Ok(root)
            });
            // Its error first, as when it stopped the run before the window
            // system was asked for anything.
            if let Some(error) = failed.borrow_mut().take() {
                return Err(error);
            }
            if let Some(Err(error)) = compiling.borrow_mut().take().map(compiled) {
                return Err(error);
            }
            Ok(ran?)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ljos_shell::ReloadStats;

    use super::*;

    #[derive(clap::Parser)]
    struct Line {
        #[command(flatten)]
        run: Run,
    }

    fn line(args: &[&str]) -> Result<Run, String> {
        use clap::Parser as _;
        Line::try_parse_from([&["ljos-run"], args].concat())
            .map(|l| l.run)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn links_and_one_instance_are_asked_for() {
        let run = line(&[
            "app.qml",
            "--open",
            "demo://users/3",
            "--open",
            "demo://about",
            "--single-instance",
            "dev.ljos.router-demo",
        ])
        .unwrap();
        assert_eq!(run.open, ["demo://users/3", "demo://about"]);
        assert_eq!(run.single_instance.as_deref(), Some("dev.ljos.router-demo"));
        for bad in ["notes", "org..notes", "org.3notes", "org.no tes"] {
            let Err(err) = line(&["app.qml", "--single-instance", bad]) else {
                panic!("{bad} was taken");
            };
            assert!(err.contains("not a desktop entry name"), "{bad}: {err}");
        }
    }

    #[test]
    fn a_type_dump_is_named_or_found_beside_the_entry() {
        assert_eq!(
            line(&["Main.qml", "--types", "own.json"]).unwrap().types,
            Some(PathBuf::from("own.json"))
        );
        assert!(line(&["Main.qml", "--types", "t", "--example", "e"]).is_err());
        let dir = tempfile::tempdir().unwrap();
        assert!(types_file(None, dir.path()).is_none());
        std::fs::write(dir.path().join(TYPES_FILE), "{}").unwrap();
        assert_eq!(
            types_file(None, dir.path())
                .map(|(_, label)| label)
                .as_deref(),
            Some(TYPES_FILE)
        );
        // Named, it need not exist to be the one read.
        let named = types_file(Some(Path::new("absent.json")), dir.path()).unwrap();
        assert_eq!(named.1, "absent.json");
        assert!(read_types(Some(named)).is_err());
    }

    #[test]
    fn a_bare_allow_flag_lets_anywhere_and_an_empty_directory_is_refused() {
        use ljos_platform::{FileAccess, FileScope};
        let run = line(&["Main.qml", "--allow-read", "--allow-write=out"]).unwrap();
        let grants = run.file_grants();
        assert_eq!(grants[0], (FileAccess::Read, FileScope::Anywhere));
        assert!(
            matches!(&grants[1], (FileAccess::Write, FileScope::Under(dir)) if dir.ends_with("out"))
        );
        // An empty `$DIR` in a wrapper must not widen the grant to every file.
        for flag in ["--allow-read=", "--allow-write="] {
            let refused = line(&["Main.qml", flag]);
            assert!(
                refused.is_err(),
                "{flag} was taken: {:?}",
                refused.map(|r| r.file_grants())
            );
        }
    }

    #[test]
    fn an_example_is_named_or_absent() {
        assert_eq!(line(&["Main.qml"]).unwrap().example, None);
        assert_eq!(
            line(&["Main.qml", "--example", "rssnews"]).unwrap().example,
            Some("rssnews".to_owned())
        );
    }

    #[test]
    fn the_application_is_given_the_file_and_what_follows_the_dashes() {
        let run = line(&["--watch", "photos/Main.qml", "--", "/pictures", "-v"]).unwrap();
        assert_eq!(
            run.arguments(),
            [program().as_str(), "photos/Main.qml", "/pictures", "-v"]
        );
        let run = line(&["Main.qml"]).unwrap();
        assert_eq!(run.arguments(), [program().as_str(), "Main.qml"]);
        // What is not after `--` is still `run`'s.
        assert!(line(&["Main.qml", "/pictures"]).is_err());
    }

    #[test]
    fn a_directory_stands_for_its_main() {
        let dir = tempfile::tempdir().unwrap();
        let given = dir.path().to_str().unwrap();
        let none = line(&[given]).unwrap().entry_file().unwrap_err();
        assert!(
            none.to_string().contains("has no Main.ljos or Main.qml"),
            "{none}"
        );
        for main in ["Main.qml", "Main.ljos"] {
            std::fs::write(dir.path().join(main), "").unwrap();
            for named in [&[given][..], &["--project", given]] {
                let run = line(named).unwrap();
                assert_eq!(run.entry_file().unwrap(), dir.path().join(main));
            }
        }
        // A file is the one named, whatever is beside it.
        let run = line(&["--project", given, "Other.ljos"]).unwrap();
        assert_eq!(run.entry_file().unwrap(), Path::new("Other.ljos"));
    }

    /// As qml6 takes `-style` out of what the application is given.
    #[test]
    fn a_style_on_the_command_line_is_chosen_and_taken_out() {
        let run = line(&["Main.qml", "--", "x", "-style", "Basic", "y"]).unwrap();
        assert_eq!(run.arguments(), [program().as_str(), "Main.qml", "x", "y"]);
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for form in [
            &["-style", "Basic"][..],
            &["-style=Basic"],
            &["--style", "Basic"],
            &["--style=Basic"],
        ] {
            assert_eq!(
                style_argument(&args(form)),
                (Some("Basic".to_owned()), vec![]),
                "{form:?}"
            );
        }
        assert_eq!(
            style_argument(&args(&["-style", "Material", "-style=Basic"])).0,
            Some("Basic".to_owned())
        );
        // Another word that begins like it is the application's.
        assert_eq!(
            style_argument(&args(&["-stylex", "-style"])),
            (None, args(&["-stylex", "-style"]))
        );
    }

    #[test]
    fn the_inspector_and_the_overlay_are_off_unless_asked_for() {
        let run = line(&["Main.qml"]).unwrap();
        assert_eq!(run.mcp, None);
        assert!(!run.mcp_redact);
        assert!(!run.top);
        let run = line(&["Main.qml", "--top"]).unwrap();
        assert!(run.top);
        assert_eq!(run.mcp, None);
    }

    #[test]
    fn a_run_keeps_qt_names_unless_it_is_told_to_lower() {
        assert!(line(&["Main.qml"]).unwrap().compat == Compat::Keep);
        let run = line(&["Main.qml", "--compat", "lower"]).unwrap();
        assert!(run.compat == Compat::Lower);
        assert!(line(&["Main.qml", "--compat", "sideways"]).is_err());
    }

    #[test]
    fn a_tier_runs_with_the_options_it_follows() {
        let asked = |args: &[&str]| {
            line(args)
                .unwrap()
                .tier_can_run()
                .map_err(|e| e.to_string())
        };
        for tier in ["device", "panel", "app", "full"] {
            asked(&["Main.ljos", "--tier", tier, "--size", "320x240"]).unwrap();
        }
        // The desktop's tiers take every option, as with no tier.
        asked(&["Main.ljos", "--tier", "app", "--watch"]).unwrap();
        // The one option whose value is looked up as the line is read.
        let media = tempfile::tempdir().unwrap();
        std::fs::write(media.path().join("qmldir"), "module App.Media\n").unwrap();
        let alias = format!("--alias=App.Media={}", media.path().display());
        for option in [
            "--watch",
            "--example=minimal",
            "--types=types.txt",
            alias.as_str(),
            "--theme=theme.json",
            "--open=app://page",
            "--allow-read",
            "--allow-write=notes",
            "--fake-media-devices",
        ] {
            let why = asked(&["Main.ljos", "--tier", "panel", option]).unwrap_err();
            let name = option.split('=').next().unwrap();
            assert!(
                why.contains(&format!("{name} does not go with --tier panel")),
                "{why}"
            );
        }
        let why = asked(&["Main.ljos", "--tier", "compact"]).unwrap_err();
        assert_eq!(why, "the \"compact\" tier is not built yet");
    }

    #[test]
    fn a_window_is_opened_unless_the_run_is_headless() {
        assert!(!line(&["Main.qml"]).unwrap().headless);
        let run = line(&["Main.qml", "--headless", "--size", "320x240", "--watch"]).unwrap();
        assert!(run.headless);
        assert!(run.watch);
        assert_eq!(run.size, Some((320.0, 240.0)));
        // A run nobody looks at is still a run: it needs no inspector.
        assert_eq!(line(&["--headless", "Main.qml"]).unwrap().mcp, None);
    }

    #[test]
    fn mcp_alone_grants_inspect() {
        let inspect = Some(CapSet::of([Cap::Inspect]));
        assert_eq!(line(&["Main.qml", "--mcp"]).unwrap().mcp, inspect);
        assert_eq!(line(&["--mcp", "Main.qml"]).unwrap().mcp, inspect);
        assert_eq!(line(&["Main.qml", "--mcp=inspect"]).unwrap().mcp, inspect);
    }

    #[test]
    fn every_capability_is_granted_by_name() {
        let all = CapSet::of([Cap::Inspect, Cap::Input, Cap::Mutate, Cap::Eval]);
        let run = line(&["Main.qml", "--mcp=inspect,input,mutate,eval"]).unwrap();
        assert_eq!(run.mcp, Some(all));
        let run = line(&["Main.qml", "--mcp=inspect,input"]).unwrap();
        assert_eq!(run.mcp, Some(CapSet::of([Cap::Inspect, Cap::Input])));
        // Eval is not implied by the others.
        let run = line(&["Main.qml", "--mcp=inspect,input,mutate"]).unwrap();
        assert!(!run.mcp.unwrap().contains(Cap::Eval));
        // The application's own tools take no references, so need no
        // inspector.
        let run = line(&["Main.qml", "--mcp=app"]).unwrap();
        assert_eq!(run.mcp, Some(CapSet::of([Cap::App])));
        let run = line(&["Main.qml", "--mcp=inspect,app"]).unwrap();
        assert_eq!(run.mcp, Some(CapSet::of([Cap::Inspect, Cap::App])));
    }

    #[test]
    fn a_capability_that_is_not_for_an_application_is_refused() {
        for apart in ["inspect,fs", "inspect,run", "fs"] {
            let e = line(&["Main.qml", &format!("--mcp={apart}")])
                .err()
                .unwrap_or_else(|| panic!("--mcp={apart} was taken"));
            assert!(e.contains("authoring server"), "{e}");
        }
        let e = line(&["Main.qml", "--mcp=input"]).err().unwrap();
        assert!(e.contains("`inspect` has to be named"), "{e}");
        let e = line(&["Main.qml", "--mcp=input,app"]).err().unwrap();
        assert!(e.contains("`inspect` has to be named"), "{e}");
        let e = line(&["Main.qml", "--mcp=everything"]).err().unwrap();
        assert!(e.contains("everything"), "{e}");
        assert!(line(&["Main.qml", "--mcp="]).is_err());
    }

    #[test]
    fn redaction_is_asked_for_with_the_inspector() {
        let run = line(&["Main.qml", "--mcp", "--mcp-redact"]).unwrap();
        assert!(run.mcp_redact);
        let e = line(&["Main.qml", "--mcp-redact"]).err().unwrap();
        assert!(e.contains("--mcp"), "{e}");
    }

    #[test]
    fn a_rate_is_granted_with_the_inspector_and_within_the_range() {
        assert_eq!(line(&["Main.qml", "--mcp"]).unwrap().mcp_rate, None);
        let run = line(&["Main.qml", "--mcp", "--mcp-rate", "100"]).unwrap();
        assert_eq!(run.mcp_rate, Some(100));
        let run = line(&["Main.qml", "--mcp", "--mcp-rate=1000"]).unwrap();
        assert_eq!(run.mcp_rate, Some(1000));
        for bad in ["0", "1001", "many"] {
            let e = line(&["Main.qml", "--mcp", "--mcp-rate", bad])
                .err()
                .unwrap();
            assert!(e.contains("from 1 to 1000"), "{bad}: {e}");
        }
        let e = line(&["Main.qml", "--mcp-rate", "100"]).err().unwrap();
        assert!(e.contains("--mcp"), "{e}");
    }

    #[test]
    fn the_address_is_chosen_with_the_inspector_and_the_lan_word_needs_it() {
        let run = line(&["Main.qml", "--mcp", "--mcp-bind=127.0.0.1:7600"]).unwrap();
        assert_eq!(run.mcp_bind, Some("127.0.0.1:7600".parse().unwrap()));
        assert!(!run.mcp_insecure_lan);
        let run = line(&[
            "Main.qml",
            "--mcp",
            "--mcp-bind=0.0.0.0:7600",
            "--mcp-insecure-lan",
        ]);
        assert!(run.unwrap().mcp_insecure_lan);
        assert!(line(&["Main.qml", "--mcp-bind=127.0.0.1:7600"]).is_err());
        let e = line(&["Main.qml", "--mcp", "--mcp-insecure-lan"])
            .err()
            .unwrap();
        assert!(e.contains("--mcp-bind"), "{e}");
        assert!(line(&["Main.qml", "--mcp", "--mcp-bind=lan"]).is_err());
    }

    #[test]
    fn a_socket_and_an_address_are_two_ways_to_listen() {
        let run = line(&["Main.qml", "--mcp", "--mcp-socket=/run/user/1/ljos.sock"]).unwrap();
        assert_eq!(run.mcp_socket, Some(PathBuf::from("/run/user/1/ljos.sock")));
        let both = line(&[
            "Main.qml",
            "--mcp",
            "--mcp-socket=/run/user/1/ljos.sock",
            "--mcp-bind=127.0.0.1:7600",
        ]);
        assert!(both.is_err());
        assert!(line(&["Main.qml", "--mcp-socket=/run/user/1/ljos.sock"]).is_err());
    }

    #[test]
    fn sizes_are_width_by_height() {
        assert_eq!(parse_size("800x600"), Ok((800.0, 600.0)));
        assert_eq!(parse_size("320X200"), Ok((320.0, 200.0)));
        assert!(parse_size("800").is_err());
        assert!(parse_size("0x600").is_err());
        assert!(parse_size("wide x tall").is_err());
    }

    #[test]
    fn the_entry_is_a_qml_file_in_its_project() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "").unwrap();
        let (root, key) = entry(&dir.path().join("Main.qml")).unwrap();
        assert_eq!(root, dir.path().canonicalize().unwrap());
        assert_eq!(key, "Main");
        assert!(entry(&dir.path().join("notes.txt")).is_err());
        assert!(entry(&dir.path().join("Gone.qml")).is_err());
        assert!(entry(dir.path()).is_err());
    }

    #[test]
    fn an_entry_below_the_project_is_keyed_by_its_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("App")).unwrap();
        std::fs::write(dir.path().join("App/Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        let (root, key) = entry_in(&dir.path().join("App/Main.qml"), dir.path()).unwrap();
        assert_eq!(root, dir.path().canonicalize().unwrap());
        assert_eq!(key, "App/Main");
        let other = tempfile::tempdir().unwrap();
        assert!(entry_in(&dir.path().join("App/Main.qml"), other.path()).is_err());
    }

    fn quiet() -> Say {
        Box::new(|_| {})
    }

    fn write(dir: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn a_run_compiles_and_tells_only_what_its_entry_reaches() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                (
                    "Main.qml",
                    "import QtQuick\nimport \"parts\"\nimport Widgets\nItem {\n  \
                     property alias page: loader.item\n  \
                     Sibling { }\n  Panel { objectName: \"panel\" }\n  Gauge { }\n  \
                     Loader { id: loader; source: \"pages/Page.qml\" }\n}\n",
                ),
                (
                    "Sibling.qml",
                    "import QtQuick\nItem {\n  property var v: siblingUnknown\n}\n",
                ),
                // Beside the entry, with a mistake, and nothing uses it.
                (
                    "Broken.qml",
                    "import QtQuick\nItem {\n  NoSuchThing { }\n}\n",
                ),
                ("parts/Panel.qml", "import QtQuick\nItem { }\n"),
                ("widgets/qmldir", "module Widgets\nGauge 1.0 Gauge.qml\n"),
                ("widgets/Gauge.qml", "import QtQuick\nItem { }\n"),
                (
                    "pages/Page.qml",
                    "import QtQuick\nItem {\n  objectName: \"page\"\n  property var v: pageUnknown\n}\n",
                ),
                // Below the entry, and nothing imports it.
                (
                    "stray/Stray.qml",
                    "import QtQuick\nItem {\n  property var v: strayUnknown\n}\n",
                ),
            ],
        );
        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let to = said.clone();
        let source = compile(
            dir.path(),
            "Main",
            None,
            None,
            &Aliases::new(),
            Compat::Keep,
            Box::new(move |line| to.lock().unwrap().push(line.to_owned())),
        )
        .unwrap();
        // Nothing but the entry is compiled before an object is made, and
        // only what it imports is read.
        assert!(said.lock().unwrap().is_empty(), "{said:?}");
        let read = ["Broken", "Main", "Sibling", "parts/Panel", "widgets/Gauge"];
        assert_eq!(source.read(), read);
        let engine = Engine::new();
        ljos_quick::register(&engine);
        let source = std::rc::Rc::new(source);
        engine.set_component_source(Shared(source.clone()));
        let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
        // The page's directory is read when the Loader asks for it.
        let read = [
            "Broken",
            "Main",
            "Sibling",
            "pages/Page",
            "parts/Panel",
            "widgets/Gauge",
        ];
        assert_eq!(source.read(), read);
        let page = engine.read_by_name(root, "page").as_object().unwrap();
        let name = engine.read_by_name(page, "objectName");
        assert_eq!(name.to_js_string().to_string(), "page");
        let said = said.lock().unwrap();
        let told = |file: &str| said.iter().any(|line| line.starts_with(file));
        assert!(told("Sibling.qml: 3:"), "{said:?}");
        assert!(told("pages/Page.qml: 4:"), "{said:?}");
        assert!(!told("stray/") && !told("Broken"), "{said:?}");
        assert_eq!(said.len(), 2, "{said:?}");
    }

    #[test]
    fn what_is_compiled_ahead_is_told_when_the_engine_asks_for_it() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("Main.qml", "import QtQuick\nItem {\n  Card { }\n}\n"),
                (
                    "Card.qml",
                    "import QtQuick\nItem {\n  property var v: cardUnknown\n  Badge { }\n}\n",
                ),
                (
                    "Badge.qml",
                    "import QtQuick\nItem {\n  property var v: badgeUnknown\n}\n",
                ),
                // Beside them, and nothing makes one.
                (
                    "Spare.qml",
                    "import QtQuick\nItem {\n  property var v: spareUnknown\n}\n",
                ),
            ],
        );
        let stopped = compile(
            dir.path(),
            "Main",
            None,
            None,
            &Aliases::new(),
            Compat::Keep,
            quiet(),
        )
        .unwrap();
        stopped.compile_ahead("Main", &AtomicBool::new(true));
        assert!(stopped.ahead().is_empty());

        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let to = said.clone();
        let source = compile(
            dir.path(),
            "Main",
            None,
            None,
            &Aliases::new(),
            Compat::Keep,
            Box::new(move |line| to.lock().unwrap().push(line.to_owned())),
        )
        .unwrap();
        source.compile_ahead("Main", &AtomicBool::new(false));
        assert_eq!(source.ahead(), ["Badge", "Card"]);
        assert!(said.lock().unwrap().is_empty(), "{said:?}");

        let engine = Engine::new();
        ljos_quick::register(&engine);
        let source = std::rc::Rc::new(source);
        engine.set_component_source(Shared(source.clone()));
        engine.create_from_url("Main", None, Vec::new()).unwrap();
        assert!(source.ahead().is_empty());
        let said = said.lock().unwrap();
        let told = |file: &str| said.iter().any(|line| line.starts_with(file));
        assert!(told("Card.qml: 3:") && told("Badge.qml: 3:"), "{said:?}");
        assert!(!told("Spare"), "{said:?}");
    }

    /// The source as the engine has it, still in the test's hands.
    struct Shared(std::rc::Rc<OnDemand<EngineOracle>>);

    impl ljos_engine::ComponentSource for Shared {
        fn load(&self, key: &str) -> Option<std::sync::Arc<ljos_ir::CompiledFile>> {
            self.0.load(key)
        }
        fn failure(&self, key: &str) -> Option<String> {
            self.0.failure(key)
        }
        fn url(&self, key: &str) -> String {
            self.0.url(key)
        }
        fn key(&self, url: &str) -> String {
            self.0.key(url)
        }

        fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
            self.0.refuse_step_up(base, rel)
        }
    }

    #[test]
    fn a_project_with_a_mistake_in_its_entry_says_where() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Main.qml"),
            "import QtQuick\nItem {\n  width: 20 +\n}\n",
        )
        .unwrap();
        let e = compile(
            dir.path(),
            "Main",
            None,
            None,
            &Aliases::new(),
            Compat::Keep,
            quiet(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("Main.qml:"), "{e}");
        std::fs::write(dir.path().join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        assert!(
            compile(
                dir.path(),
                "Main",
                None,
                None,
                &Aliases::new(),
                Compat::Keep,
                quiet()
            )
            .is_ok()
        );
        // An example without a backend compiles as before.
        assert!(
            compile(
                dir.path(),
                "Main",
                Some("no-such-example"),
                None,
                &Aliases::new(),
                Compat::Keep,
                quiet()
            )
            .is_ok()
        );
        assert!(
            compile(
                dir.path(),
                "Gone",
                None,
                None,
                &Aliases::new(),
                Compat::Keep,
                quiet()
            )
            .is_err()
        );
    }

    #[test]
    fn a_file_with_a_mistake_that_nothing_makes_does_not_stop_the_run() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Main.qml"), "import QtQuick\nItem {}\n").unwrap();
        std::fs::write(
            dir.path().join("Broken.qml"),
            "import QtQuick\nItem {\n  NoSuchThing { }\n}\n",
        )
        .unwrap();
        let source = compile(
            dir.path(),
            "Main",
            None,
            None,
            &Aliases::new(),
            Compat::Keep,
            quiet(),
        )
        .unwrap();
        let engine = Engine::new();
        ljos_quick::register(&engine);
        engine.set_component_source(source);
        assert!(engine.create_from_url("Main", None, Vec::new()).is_ok());
        let e = engine
            .create_from_url("Broken", None, Vec::new())
            .unwrap_err()
            .to_string();
        assert!(e.contains("Broken.qml:3:"), "{e}");
    }

    #[test]
    fn a_reload_is_told_in_one_line() {
        let line = describe(&Report::Reloaded(ReloadStats {
            generation: 2,
            build: Duration::from_micros(9100),
            apply: Duration::from_micros(3200),
            kept: 41,
            fresh: 2,
            remounted: 0,
            warnings: Vec::new(),
            saved: std::time::Instant::now(),
            quiet: Duration::from_micros(15_000),
            waited: Duration::ZERO,
            shown: Some(Duration::from_micros(48_300)),
        }));
        assert_eq!(
            line,
            "reloaded in 12.3 ms (compile 9.1 ms, apply 3.2 ms): 41 kept, 2 new, 0 made again; \
             shown 48.3 ms after the save"
        );
        assert_eq!(describe(&Report::Cleared), "the files are what runs again");
        assert_eq!(
            describe(&Report::Theme {
                generation: 3,
                apply: std::time::Duration::from_micros(400),
            }),
            "the theme was set again in 0.4 ms (generation 3); nothing was made again"
        );
        assert_eq!(
            describe(&Report::Pictures { shown: 2 }),
            "2 images show the saved pictures"
        );
        let warning = |line| ljos_compiler::CompileFault {
            file: "Used.qml".to_owned(),
            line,
            column: 19,
            message: "`usedUnknown` is not a name in sight".to_owned(),
        };
        assert_eq!(
            describe(&Report::Warnings(vec![warning(3), warning(4)])),
            "Used.qml:3:19: `usedUnknown` is not a name in sight\n\
             ljos: Used.qml:4:19: `usedUnknown` is not a name in sight"
        );
    }
}
