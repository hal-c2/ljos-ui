//! One directory of QML as a program of its own, built by
//! `mise run bundle DIR`: the QML compiled into the pack this program
//! carries, and only the parts of the toolkit its QML reaches.
//!
//! ```text
//! packed-app [--allow-read=DIR]… [--allow-write=DIR]… [--user-dir=DIR] [--update=FILE] [--slots=DIR [--stage=FILE]] [--headless] [--] [ARGUMENT]…
//! ```
//!
//! `--allow-read` and `--allow-write` let the application's scripts read
//! or write the files under a directory with `fetch`, as `ljos run`'s
//! options of the same names do. `--user-dir` lays the files of a
//! directory over the application's while it runs (`App::user_qml`), in a
//! program built with `user-qml`. `--update` runs an update's pack in
//! place of the one built in, when it reaches only what the program
//! kept: an update `ljos update DIR --for` this program made. One that
//! reaches more is refused with an error naming what is missing, and the
//! program runs its own pack (§7 S9). `--slots` keeps updates in a
//! directory's A/B slots instead (`App::update_slots`): `--stage` puts
//! one in the slot not running, which the program then runs on trial, and
//! keeps once it has run 30 s with nothing down; a trial the program ends
//! before then is rolled back at the next start. `--headless` runs it with
//! no window. The
//! arguments after them, or after `--`, are the application's own:
//! `Application.arguments` holds the program and then those.

/// What the program registers of the toolkit, as its build wrote it from
/// what the QML reaches (`build.rs`).
mod modules {
    include!(concat!(env!("OUT_DIR"), "/modules.rs"));
}

use std::process::{ExitCode, Termination as _};

// Naming the crate is what links it: rustc then finds `ljos` inside the
// shared runtime and takes it from there instead of linking its own copy.
#[cfg(feature = "dylib")]
use ljos_dylib as _;

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args()) {
        Ok(options) => options,
        Err(e) => return refused(&e),
    };
    let mut app = ljos::App::new(env!("LJOS_APP_TITLE"))
        .source(ljos::include_qml!("qml.pack"))
        .root(env!("LJOS_APP_ROOT"))
        .register(modules::register);
    if let Some(update) = &options.update {
        app = app.update(modules::KEPT, update);
    }
    if let Some(dir) = &options.slots {
        if let Some(file) = &options.stage
            && let Err(e) = stage(dir, file)
        {
            return refused(&e);
        }
        app = app.update_slots(modules::KEPT, ljos::UpdateSlots::new(dir));
    }
    for dir in options.read {
        app = app.allow_read(dir);
    }
    for dir in options.write {
        app = app.allow_write(dir);
    }
    if let Some(dir) = options.user {
        app = match with_user_dir(app, dir) {
            Ok(app) => app,
            Err(e) => return refused(&e),
        };
    }
    let app = app.arguments(options.own);
    let ran = if options.headless {
        app.run_headless()
    } else {
        app.run()
    };
    match ran {
        Ok(exit) => exit.report(),
        Err(e) => {
            eprintln!("packed-app: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A command line the program cannot run: said, and the program ends
/// with status 2.
fn refused(why: &str) -> ExitCode {
    eprintln!("packed-app: {why}");
    ExitCode::from(2)
}

/// The update in `file` put in a slot of `dir`, to run on trial.
fn stage(dir: &str, file: &str) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|e| format!("--stage={file}: {e}"))?;
    ljos::update::Slots::open(dir)
        .and_then(|mut slots| slots.stage(&bytes))
        .map(|_| ())
        .map_err(|e| format!("--slots={dir}: {e}"))
}

/// `app` with the files of the user's directory `dir` over its own.
#[cfg(feature = "user-qml-module")]
fn with_user_dir(app: ljos::App, dir: String) -> Result<ljos::App, String> {
    Ok(app.user_qml(ljos::UserQml::dir(dir).on_fault(|fault| eprintln!("packed-app: {fault}"))))
}

/// A program built without `user-qml` reads no user's directory: one
/// asked for is refused, never dropped unsaid.
#[cfg(not(feature = "user-qml-module"))]
fn with_user_dir(_: ljos::App, dir: String) -> Result<ljos::App, String> {
    Err(format!(
        "--user-dir={dir}: built without user-qml (mise run bundle --with user-qml)"
    ))
}

/// The command line split into the program's options and the
/// application's own arguments.
#[derive(Debug, Default, PartialEq)]
struct Options {
    headless: bool,
    read: Vec<String>,
    write: Vec<String>,
    /// An update's pack to run in place of the one built in.
    update: Option<String>,
    /// The directory of the A/B slots the program keeps its updates in.
    slots: Option<String>,
    /// An update to put in a slot, to run on trial.
    stage: Option<String>,
    /// The directory whose files the user changes the application with.
    user: Option<String>,
    /// The program, then the application's arguments: what
    /// `Application.arguments` holds.
    own: Vec<String>,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let program = args.next().unwrap_or_else(|| "packed-app".to_owned());
        let mut options = Options {
            own: vec![program],
            ..Options::default()
        };
        let mut ours = true;
        let mut rest = args.peekable();
        while let Some(arg) = rest.next() {
            if !ours {
                options.own.push(arg);
                continue;
            }
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (arg.clone(), None),
            };
            match name.as_str() {
                "--" => ours = false,
                "--headless" if value.is_none() => options.headless = true,
                "--update" => {
                    let Some(file) = value.or_else(|| rest.next()) else {
                        return Err("--update needs a file".to_owned());
                    };
                    options.update = Some(file);
                }
                "--slots" => {
                    let Some(dir) = value.or_else(|| rest.next()) else {
                        return Err("--slots needs a directory".to_owned());
                    };
                    options.slots = Some(dir);
                }
                "--stage" => {
                    let Some(file) = value.or_else(|| rest.next()) else {
                        return Err("--stage needs a file".to_owned());
                    };
                    options.stage = Some(file);
                }
                "--user-dir" => {
                    let Some(dir) = value.or_else(|| rest.next()) else {
                        return Err(format!("{name} needs a directory"));
                    };
                    options.user = Some(dir);
                }
                "--allow-read" | "--allow-write" => {
                    let Some(dir) = value.or_else(|| rest.next()) else {
                        return Err(format!("{name} needs a directory"));
                    };
                    if name == "--allow-read" {
                        options.read.push(dir);
                    } else {
                        options.write.push(dir);
                    }
                }
                _ => {
                    // The first argument that is not ours starts the
                    // application's own, as `ljos run`'s `--` would.
                    ours = false;
                    options.own.push(arg);
                }
            }
        }
        if options.stage.is_some() && options.slots.is_none() {
            return Err("--stage needs --slots: the directory to stage it in".to_owned());
        }
        if options.update.is_some() && options.slots.is_some() {
            return Err(
                "--update and --slots: run an update or keep them in slots, not both".to_owned(),
            );
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::Options;

    #[cfg(not(feature = "user-qml-module"))]
    #[test]
    fn a_users_directory_is_refused_by_a_program_built_without_user_qml() {
        let Err(why) = super::with_user_dir(ljos::App::new("refused"), "user".to_owned()) else {
            panic!("a user's directory is taken by a program that reads none");
        };
        assert!(why.contains("--user-dir=user"), "{why}");
        assert!(why.contains("--with user-qml"), "{why}");
        assert_eq!(super::refused(&why), std::process::ExitCode::from(2));
    }

    fn parse(line: &[&str]) -> Result<Options, String> {
        Options::parse(line.iter().map(|s| (*s).to_owned()))
    }

    fn own(line: &[&str]) -> Vec<String> {
        line.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_directory_is_given_after_an_equals_sign_or_as_the_next_argument() {
        let options = parse(&["app", "--allow-read=/mail", "--allow-write", "/drafts"]).unwrap();
        assert_eq!(options.read, ["/mail"]);
        assert_eq!(options.write, ["/drafts"]);
        assert_eq!(options.own, own(&["app"]));
    }

    #[test]
    fn an_access_option_with_no_directory_is_refused() {
        assert_eq!(
            parse(&["app", "--allow-write"]).unwrap_err(),
            "--allow-write needs a directory"
        );
    }

    #[test]
    fn an_update_is_given_after_an_equals_sign_or_as_the_next_argument() {
        assert_eq!(
            parse(&["app", "--update=/u.pack"])
                .unwrap()
                .update
                .as_deref(),
            Some("/u.pack")
        );
        let options = parse(&["app", "--update", "/u.pack", "--headless"]).unwrap();
        assert_eq!(options.update.as_deref(), Some("/u.pack"));
        assert!(options.headless);
        assert_eq!(
            parse(&["app", "--update"]).unwrap_err(),
            "--update needs a file"
        );
    }

    #[test]
    fn slots_and_a_staged_update_are_given_like_an_update() {
        let options = parse(&["app", "--slots=/s", "--stage", "/u.pack"]).unwrap();
        assert_eq!(options.slots.as_deref(), Some("/s"));
        assert_eq!(options.stage.as_deref(), Some("/u.pack"));
        assert_eq!(
            parse(&["app", "--stage=/u.pack"]).unwrap_err(),
            "--stage needs --slots: the directory to stage it in"
        );
        assert!(
            parse(&["app", "--slots=/s", "--update=/u.pack"])
                .unwrap_err()
                .contains("not both")
        );
        assert_eq!(
            parse(&["app", "--slots"]).unwrap_err(),
            "--slots needs a directory"
        );
    }

    #[test]
    fn the_users_directory_is_given_like_an_access_directory() {
        assert_eq!(
            parse(&["app", "--user-dir=/home/me/app"])
                .unwrap()
                .user
                .as_deref(),
            Some("/home/me/app")
        );
        assert_eq!(
            parse(&["app", "--user-dir", "/x", "--headless"])
                .unwrap()
                .user
                .as_deref(),
            Some("/x")
        );
        assert_eq!(
            parse(&["app", "--user-dir"]).unwrap_err(),
            "--user-dir needs a directory"
        );
    }

    #[test]
    fn headless_is_a_flag_and_takes_no_value() {
        assert!(parse(&["app", "--headless"]).unwrap().headless);
        let options = parse(&["app", "--headless=yes"]).unwrap();
        assert!(!options.headless);
        assert_eq!(options.own, own(&["app", "--headless=yes"]));
    }

    #[test]
    fn after_a_double_dash_everything_is_the_applications() {
        let options = parse(&["app", "--headless", "--", "--allow-read=/x", "--headless"]).unwrap();
        assert!(options.headless);
        assert!(options.read.is_empty());
        assert_eq!(options.own, own(&["app", "--allow-read=/x", "--headless"]));
    }

    #[test]
    fn the_first_argument_not_ours_starts_the_applications() {
        let options = parse(&["app", "--store", "/mail", "--headless"]).unwrap();
        assert!(!options.headless);
        assert_eq!(options.own, own(&["app", "--store", "/mail", "--headless"]));
    }

    #[test]
    fn with_nothing_after_the_program_the_application_is_told_only_its_name() {
        assert_eq!(
            parse(&["app"]).unwrap(),
            Options {
                own: own(&["app"]),
                ..Options::default()
            }
        );
    }
}
