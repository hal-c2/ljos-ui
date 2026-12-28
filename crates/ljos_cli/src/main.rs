//! The `ljos` command line: each subcommand is a variant of [`Command`],
//! and most have a module of their own.

use std::{path::PathBuf, process::ExitCode, sync::Arc};

use anyhow::Context;
use clap::{Parser, Subcommand};
use ljos_mcp_author::{AuthorServer, LjosFrontEnd, Project};
use ljos_mcp_core::CapSet;

mod android;
mod attach;
mod audit;
#[cfg(target_os = "linux")]
mod bench;
mod bundle;
mod check;
mod demand;
mod design;
mod fake_media;
mod fmt;
mod generated;
mod glyphs;
#[cfg(feature = "dhat-heap")]
mod heap;

// What the inspector's memory answer counts as Rust's; the dhat build has
// its own allocator.
#[cfg(not(feature = "dhat-heap"))]
#[global_allocator]
static ALLOC: ljos_shell::CountingAlloc = ljos_shell::CountingAlloc;
mod i18n;
mod lsp;
mod migrate;
mod new;
mod observe;
mod package;
mod parent;
mod preview;
mod render;
mod run;
mod script_cost;
mod shaders;
mod signals;
// The writer an application on the facade logs through too: one queue,
// off the UI thread, never waited for.
use ljos_runtime::stderr;
mod stdout;
mod test;
mod tier;
mod types;
mod update;
mod walk;

#[derive(Parser)]
#[command(name = "ljos", version, about = "Ljós UI toolkit")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start an application: a directory with a window, a test and the
    /// file its tier is set in, which `ljos run`, `ljos test` and
    /// `ljos bundle` take as it is.
    New(new::New),
    /// Serve the authoring MCP server on stdio.
    Mcp {
        /// Directory the server may read; every path is confined to it.
        #[arg(long, default_value = ".")]
        project: PathBuf,
        /// Extra capabilities to grant, comma separated:
        /// inspect, input, mutate, eval, fs, run. Authoring is read-only by default.
        #[arg(long, value_parser = CapSet::parse_list, default_value = "")]
        caps: CapSet,
        /// The program `features_run` starts to run scenarios, for a project
        /// whose runner is not found by itself. It is given
        /// `[--input <glob>] [-t <tags>] [-n <name>] [--backlog]` and
        /// `LJOS_BDD_BACKEND`, in the project's directory.
        #[arg(long, value_name = "PROGRAM")]
        features_runner: Option<PathBuf>,
    },
    /// Translation catalogues.
    I18n {
        #[command(subcommand)]
        command: i18n::I18nCommand,
    },
    /// Compile projects of `.ljos` and `.qml` files and report what the
    /// compiler says; with `--stats`, how many expressions run in the
    /// tier-1 binding VM.
    Check(check::Check),
    /// The table of types Ljós's API is checked against, for another
    /// tool: `--dts` writes it as TypeScript declarations.
    Types(types::Types),
    /// Serve the language server protocol on stdio, for an editor: what
    /// `ljos check` finds in an open `.ljos` or `.qml` file, `.ts` or
    /// `.lts` module, at its place in the text, and the rename of a `.ts`
    /// module to `.lts`.
    Lsp,
    /// Run the design audit on what a `.ljos` or `.qml` file shows, under
    /// a matrix of settings (colour scheme, contrast, text size, window
    /// size); exits with 1 when it finds an error.
    Audit(audit::Audit),
    /// Open a window on a `.ljos` or `.qml` file, or on the `Main` of a
    /// directory; with `--watch`, apply every save to the running
    /// application.
    Run(run::Run),
    /// Draw a project to a PNG without a window, after letting a stated
    /// time pass; what `mise run gallery` renders with.
    Render(render::Render),
    /// Run the `TestCase`s of `tst_*.ljos` and `tst_*.qml` files on a
    /// virtual clock and print the results as Qt's runner for QML tests
    /// does; the exit status is the number of failed tests.
    Test(test::Test),
    /// Lay `.ljos` and `.qml` files out the one way the formatter knows:
    /// `--check` says which files are not laid out, `--diff` shows what
    /// would change.
    Fmt(fmt::Fmt),
    /// Rewrite files in Qt's QML in Ljós's own API (`Ljos.Ui`), with the
    /// edits `ljos render --compat=lower` makes as a file loads; without
    /// `--write`, say what would change.
    Migrate(migrate::Migrate),
    /// Compile the GLSL 440 shaders of `ShaderEffect`s to `.ljsh` files
    /// beside them, for an application that compiles none at run time:
    /// `--check` says which are missing or out of date.
    Shaders(shaders::Shaders),
    /// Bake the glyphs a program reaches, at the sizes and weights its
    /// styles name, into one read-only file for a device that lays text
    /// out with no shaper (`ljos_glyphs`).
    Glyphs(glyphs::Glyphs),
    /// Make an update of an installed program's QML: compile a directory
    /// into a pack for the program (`--for` its binary or the `kept.json`
    /// its build wrote) and say whether it takes it. Exits with 2, writing
    /// nothing, when the update reaches what a shaken program left out.
    Update(update::Update),
    /// Build a directory of `.ljos` and `.qml` files into one small program
    /// that needs neither `ljos` nor the files, with the parts of the
    /// toolkit its QML reaches and no others. Needs Rust; the first build
    /// compiles the toolkit. With `--dylib`, a program and the shared
    /// runtime it loads.
    Bundle(Box<bundle::Bundle>),
    /// Measure QML applications on Ljós and on Qt inside a limit on
    /// memory and CPU (a systemd scope); writes `report.json` and
    /// `report.md`. Exits with 2 when an application was not inside the
    /// limit asked for.
    #[cfg(target_os = "linux")]
    Bench(Box<bench::Bench>),
    /// Open a window on a running application, as Erlang's observer
    /// opens one on a node: its processes, its mailboxes, its objects
    /// with their properties for editing and a picture of the one picked,
    /// and its supervision tree with the faults it took.
    /// The application is one started with `ljos run --mcp`.
    Observe(observe::Observe),
    /// Serve a running application's inspector on stdio, for an MCP
    /// client that starts its servers as programs: each line is one
    /// JSON-RPC message, posted to the inspector's port or Unix socket.
    /// The application is one started with `ljos run --mcp`.
    Attach(attach::Attach),
    /// An application on Android: `bundle` builds its package, `run`
    /// installs and starts it on a phone or emulator.
    Android {
        #[command(subcommand)]
        command: android::AndroidCommand,
    },
    /// The module Ljos.Design: `export` writes it as QML files, `tokens`
    /// takes a theme file to Design Tokens for a design tool and back.
    Design {
        #[command(subcommand)]
        command: design::DesignCommand,
    },
    /// Zipped packages an application installs while it runs: `pack`
    /// makes one, `inspect` reads one, `install`, `list`, `rollback` and
    /// `remove` do what the application's installer does.
    Package {
        #[command(subcommand)]
        command: package::PackageCommand,
    },
    /// What `ljos bench` starts an application through.
    #[cfg(target_os = "linux")]
    #[command(hide = true)]
    BenchGate(bench::Gate),
}

fn main() -> ExitCode {
    #[cfg(feature = "dhat-heap")]
    heap::start();
    // Every style is linked, so a program that chooses none has its
    // platform's, as under `qml6`.
    ljos_compiler::add_linked_styles(ljos_styles::style_names());
    let status = match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // stdout carries the MCP protocol; diagnostics go to stderr.
            stderr::line(&format!("ljos: {e:#}"));
            ExitCode::FAILURE
        }
    };
    shut_down_web_pages();
    stderr::flush();
    status
}

/// Ends the process with `status` once what it logged is written.
fn exit(status: i32) -> ! {
    shut_down_web_pages();
    stderr::flush();
    std::process::exit(status)
}

/// Pages a command showed close, and the web engine shuts down on the
/// thread that ran it, or its threads keep the process from ending.
fn shut_down_web_pages() {
    #[cfg(feature = "webengine")]
    ljos_webengine::shutdown();
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse_from(test::arguments(std::env::args_os()));
    // Same reason: logs must never touch stdout.
    tracing_subscriber::fmt()
        .with_writer(stderr::events)
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing::level_filters::LevelFilter::WARN.into())
                .with_env_var("LJOS_LOG")
                .from_env_lossy(),
        )
        .init();
    match cli.command {
        Command::New(new) => new.run(),
        Command::Mcp {
            project,
            caps,
            features_runner,
        } => {
            let project = Project::open(&project)?;
            let front = LjosFrontEnd::new(project.root());
            let server = AuthorServer::new(project, Arc::new(front));
            let server = match features_runner {
                Some(program) => server.with_runner(program),
                None => server,
            };
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("starting the async runtime")?
                .block_on(ljos_mcp_author::serve_stdio(server, caps))?;
            Ok(())
        }
        Command::I18n { command } => i18n::run(command),
        Command::Design { command } => match design::run(command)? {
            0 => Ok(()),
            status => exit(status),
        },
        Command::Android { command } => android::run(command),
        Command::Package { command } => package::run(command),
        Command::Check(check) => check.run(),
        Command::Types(types) => types.run(),
        Command::Lsp => match lsp::run()? {
            0 => Ok(()),
            status => exit(status),
        },
        Command::Audit(audit) => match audit.run()? {
            0 => Ok(()),
            status => exit(status),
        },
        // An application ends the command with the code it asked for.
        Command::Run(run) => match run.run()?.code() {
            0 => Ok(()),
            code => exit(code),
        },
        Command::Observe(observe) => observe.run(),
        Command::Attach(attach) => attach.run(),
        // The status says whether a picture was written; why not is in the
        // notes it printed.
        Command::Render(render) => {
            if render.run() {
                Ok(())
            } else {
                exit(1)
            }
        }
        // The status is how many tests failed, which is what Qt's runner
        // gives a script that runs a suite on both.
        Command::Test(test) => match test.run()? {
            0 => Ok(()),
            failed => exit(i32::from(failed)),
        },
        // 1 is `--check` finding a file to lay out, 2 a file that does not
        // parse; both are for a script to tell apart.
        Command::Fmt(fmt) => match fmt.run() {
            0 => Ok(()),
            status => exit(status),
        },
        // 2 is a file that could not be read or written.
        Command::Migrate(migrate) => match migrate.run() {
            0 => Ok(()),
            status => exit(i32::from(status)),
        },
        // 1 is a style the bake cannot know.
        Command::Glyphs(glyphs) => match glyphs.run()? {
            0 => Ok(()),
            status => exit(status),
        },
        // As `fmt`: 1 is `--check` finding work, 2 a shader in error.
        Command::Shaders(shaders) => match shaders.run() {
            0 => Ok(()),
            status => exit(status),
        },
        // 2 is an update the program would refuse, for a script to tell
        // from one that does not compile (1).
        Command::Update(update) => match update.run()? {
            0 => Ok(()),
            status => exit(i32::from(status)),
        },
        Command::Bundle(bundle) => match bundle.run()? {
            0 => Ok(()),
            status => exit(i32::from(status)),
        },
        #[cfg(target_os = "linux")]
        Command::Bench(bench) => match bench.run()? {
            0 => Ok(()),
            status => exit(status),
        },
        // Returns only when the application could not be started.
        #[cfg(target_os = "linux")]
        Command::BenchGate(gate) => Err(gate.run()),
    }
}
