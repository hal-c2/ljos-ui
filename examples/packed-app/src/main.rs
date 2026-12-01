//! One directory of QML as a program of its own, built by
//! `mise run bundle DIR`: the QML compiled into the pack this program
//! carries, and only the parts of the toolkit its features name.
//!
//! ```text
//! packed-app [--allow-read=DIR]… [--allow-write=DIR]… [--headless] [--] [ARGUMENT]…
//! ```
//!
//! `--allow-read` and `--allow-write` let the application's scripts read
//! or write the files under a directory with `fetch`, as `ljos run`'s
//! options of the same names do. `--headless` runs it with no window. The
//! arguments after them, or after `--`, are the application's own:
//! `Application.arguments` holds the program and then those.

mod modules;

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_else(|| "packed-app".to_owned());
    let mut app = ljos::App::new(env!("LJOS_APP_TITLE"))
        .source(ljos::include_qml!("qml.pack"))
        .root(env!("LJOS_APP_ROOT"))
        .register(modules::register);
    let mut headless = false;
    let mut own = vec![program];
    let mut options = true;
    let mut rest = args.peekable();
    while let Some(arg) = rest.next() {
        if !options {
            own.push(arg);
            continue;
        }
        let (name, value) = match arg.split_once('=') {
            Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
            None => (arg.clone(), None),
        };
        match name.as_str() {
            "--" => options = false,
            "--headless" if value.is_none() => headless = true,
            "--allow-read" | "--allow-write" => {
                let Some(dir) = value.or_else(|| rest.next()) else {
                    eprintln!("packed-app: {name} needs a directory");
                    return ExitCode::from(2);
                };
                app = if name == "--allow-read" {
                    app.allow_read(dir)
                } else {
                    app.allow_write(dir)
                };
            }
            _ => {
                // The first argument that is not ours starts the
                // application's own, as `ljos run`'s `--` would.
                options = false;
                own.push(arg);
            }
        }
    }
    let app = app.arguments(own);
    let ran = if headless {
        app.run_headless()
    } else {
        app.run()
    };
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("packed-app: {e}");
            ExitCode::FAILURE
        }
    }
}
