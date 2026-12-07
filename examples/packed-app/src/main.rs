//! One directory of QML as a program of its own, built by
//! `mise run bundle DIR`: the QML compiled into the pack this program
//! carries, and only the parts of the toolkit its QML reaches.
//!
//! ```text
//! packed-app [--allow-read=DIR]… [--allow-write=DIR]… [--user-dir=DIR] [--headless] [--] [ARGUMENT]…
//! ```
//!
//! `--allow-read` and `--allow-write` let the application's scripts read
//! or write the files under a directory with `fetch`, as `ljos run`'s
//! options of the same names do. `--user-dir` lays the files of a
//! directory over the application's while it runs (`App::user_qml`), in a
//! program built with `user-qml`. `--headless` runs it with no window. The
//! arguments after them, or after `--`, are the application's own:
//! `Application.arguments` holds the program and then those.

/// What the program registers of the toolkit, as its build wrote it from
/// what the QML reaches (`build.rs`).
mod modules {
    include!(concat!(env!("OUT_DIR"), "/modules.rs"));
}

use std::process::ExitCode;

// Naming the crate is what links it: rustc then finds `ljos` inside the
// shared runtime and takes it from there instead of linking its own copy.
#[cfg(feature = "dylib")]
use ljos_dylib as _;

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args()) {
        Ok(options) => options,
        Err(e) => {
            eprintln!("packed-app: {e}");
            return ExitCode::from(2);
        }
    };
    let mut app = ljos::App::new(env!("LJOS_APP_TITLE"))
        .source(ljos::include_qml!("qml.pack"))
        .root(env!("LJOS_APP_ROOT"))
        .register(modules::register);
    for dir in options.read {
        app = app.allow_read(dir);
    }
    for dir in options.write {
        app = app.allow_write(dir);
    }
    if let Some(dir) = options.user {
        #[cfg(feature = "user-qml-module")]
        {
            app = app.user_qml(
                ljos::UserQml::dir(dir).on_fault(|fault| eprintln!("packed-app: {fault}")),
            );
        }
        #[cfg(not(feature = "user-qml-module"))]
        {
            eprintln!(
                "packed-app: --user-dir={dir}: built without user-qml (mise run bundle --with user-qml)"
            );
            return ExitCode::from(2);
        }
    }
    let app = app.arguments(options.own);
    let ran = if options.headless {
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

/// The command line split into the program's options and the
/// application's own arguments.
#[derive(Debug, Default, PartialEq)]
struct Options {
    headless: bool,
    read: Vec<String>,
    write: Vec<String>,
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
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::Options;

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
