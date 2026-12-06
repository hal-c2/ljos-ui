//! One directory of QML as a program of its own, built by
//! `mise run bundle DIR`: the QML compiled into the pack this program
//! carries, and only the parts of the toolkit its QML reaches.
//!
//! ```text
//! packed-app [--allow-read=DIR]… [--allow-write=DIR]… [--update=FILE] [--headless] [--] [ARGUMENT]…
//! ```
//!
//! `--allow-read` and `--allow-write` let the application's scripts read
//! or write the files under a directory with `fetch`, as `ljos run`'s
//! options of the same names do. `--update` runs an update's pack in place
//! of the one built in, when it reaches only what the program kept: an
//! update `ljos update DIR --for` this program made. One that reaches more
//! is refused with an error naming what is missing, and the program runs
//! its own pack (§7 S9). `--headless` runs it with no window. The
//! arguments after them, or after `--`, are the application's own:
//! `Application.arguments` holds the program and then those.

/// What the program registers of the toolkit, as its build wrote it from
/// what the QML reaches (`build.rs`).
mod modules {
    include!(concat!(env!("OUT_DIR"), "/modules.rs"));
}

use std::process::ExitCode;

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
    if let Some(update) = &options.update {
        app = app.update(modules::KEPT, update);
    }
    for dir in options.read {
        app = app.allow_read(dir);
    }
    for dir in options.write {
        app = app.allow_write(dir);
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
    /// An update's pack to run in place of the one built in.
    update: Option<String>,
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
