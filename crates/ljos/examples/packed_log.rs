//! An application whose QML comes compiled in a pack, run headlessly,
//! and where what it logs goes: the four choices an application has.
//! A shipped application embeds its pack (`ljos::include_qml!`); this one
//! reads the pack from a file, so that one program runs any QML. The
//! scenarios of `features/tooling/packed-log.feature` run it.
//!
//! ```text
//! cargo run -p ljos --example packed_log -- app.pack Main [stderr|own|setup|kept] [-- ARGUMENT…]
//! ```
//!
//! The arguments after a second `--` are the application's own: its
//! `Application.arguments` holds the program and then those.
//!
//! - `stderr`, the default: the log goes to stderr, a line each after its
//!   level (`debug: hello`), as `ljos run` writes it.
//! - `own`: a handler of the application's own ([`ljos::App::on_log`])
//!   writes each entry to stdout (`heard debug: hello`) instead.
//! - `setup`: the same handler, set on the Engine in the setup, wins over
//!   the builder's choice of stderr.
//! - `kept`: nothing is written while it runs ([`ljos::App::log_to_stderr`]
//!   with `false`); the Engine keeps the log, and at the end the program
//!   says on stdout how many entries it kept.
//!
//! With `LJOS_PACKED_KEPT` naming a file of the kept set in the binary
//! form a program carries (`ljos::update::Installed::to_binary`, what
//! `modules.rs`'s `KEPT` holds) and `LJOS_PACKED_UPDATE` an update's pack, it runs the update in place of
//! the pack when the program the kept set describes takes it, and else
//! says why not and runs the pack ([`ljos::App::update`];
//! `features/tooling/tree-shaking.feature`).
//!
//! With `LJOS_PACKED_KEPT` and `LJOS_PACKED_SLOTS` naming a directory of
//! update slots, it runs what the slots say ([`ljos::App::update_slots`]):
//! `LJOS_PACKED_STAGE` names an update to store there first, to run on
//! trial, and `LJOS_PACKED_ROLL_BACK=1` rolls the slots back first, as a
//! program told to by its server would. `LJOS_UPDATE_TRIAL_MS` sets how
//! long a trial runs before it is promoted.

use std::cell::RefCell;
use std::process::{ExitCode, Termination as _};
use std::rc::Rc;

use ljos::prelude::*;

/// The kept set `kept` names, once the slots in `slots` have taken what
/// the variables give them: an update to stage, a roll back.
fn slotted(kept: &std::ffi::OsStr, slots: &std::path::Path) -> Result<Vec<u8>, String> {
    let kept = std::fs::read(kept).map_err(|e| format!("{}: {e}", kept.to_string_lossy()))?;
    let mut store =
        ljos::update::Slots::open(slots).map_err(|e| format!("{}: {e}", slots.display()))?;
    if std::env::var_os("LJOS_PACKED_ROLL_BACK").is_some_and(|v| v == "1") {
        let done = store
            .roll_back()
            .map_err(|e| format!("{}: {e}", slots.display()))?;
        eprintln!("packed_log: rolled back: {done}");
    }
    if let Some(stage) = std::env::var_os("LJOS_PACKED_STAGE") {
        let bytes =
            std::fs::read(&stage).map_err(|e| format!("{}: {e}", stage.to_string_lossy()))?;
        store
            .stage(&bytes)
            .map_err(|e| format!("{}: {e}", slots.display()))?;
    }
    Ok(kept)
}

/// The application's own handler: its log on stdout.
fn heard(entry: &LogEntry) {
    println!("heard {}", entry.line());
}

fn main() -> ExitCode {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_default();
    let mut args: Vec<String> = args.collect();
    let own: Vec<String> = match args.iter().position(|a| a == "--") {
        Some(at) => std::iter::once(program)
            .chain(args.drain(at..).skip(1))
            .collect(),
        None => vec![program],
    };
    let [pack, root, rest @ ..] = args.as_slice() else {
        eprintln!("usage: packed_log PACK ROOT [stderr|own|setup|kept] [-- ARGUMENT…]");
        return ExitCode::from(2);
    };
    let source = match std::fs::read(pack)
        .map_err(|e| e.to_string())
        .and_then(|bytes| ljos::MapSource::from_pack(&bytes).map_err(|e| e.to_string()))
    {
        Ok(source) => source,
        Err(e) => {
            eprintln!("packed_log: {pack}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut app = ljos::App::new("Packed").source(source).arguments(own);
    if let (Some(kept), Some(update)) = (
        std::env::var_os("LJOS_PACKED_KEPT"),
        std::env::var_os("LJOS_PACKED_UPDATE"),
    ) {
        let kept = match std::fs::read(&kept) {
            Ok(kept) => kept,
            Err(e) => {
                eprintln!("packed_log: {}: {e}", kept.to_string_lossy());
                return ExitCode::FAILURE;
            }
        };
        app = app.update(&kept, update);
    } else if let (Some(kept), Some(slots)) = (
        std::env::var_os("LJOS_PACKED_KEPT"),
        std::env::var_os("LJOS_PACKED_SLOTS"),
    ) {
        match slotted(&kept, slots.as_ref()) {
            Ok(kept) => app = app.update_slots(&kept, ljos::UpdateSlots::new(slots)),
            Err(e) => {
                eprintln!("packed_log: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let root = root.clone();
    let kept: Rc<RefCell<Option<Rc<Engine>>>> = Rc::default();
    let ran = match rest.first().map(String::as_str).unwrap_or("stderr") {
        "stderr" => app.root(root).run_headless(),
        "own" => app.root(root).on_log(heard).run_headless(),
        "setup" => app.log_to_stderr(true).run_headless_with(move |setup| {
            setup.engine().set_log_handler(heard);
            make(setup, &root)
        }),
        "kept" => {
            let keep = Rc::clone(&kept);
            app.log_to_stderr(false).run_headless_with(move |setup| {
                *keep.borrow_mut() = Some(Rc::clone(setup.engine()));
                make(setup, &root)
            })
        }
        other => {
            eprintln!("packed_log: no log choice {other:?}: stderr, own, setup or kept");
            return ExitCode::from(2);
        }
    };
    let exit = match ran {
        Ok(exit) => exit,
        Err(e) => {
            eprintln!("packed_log: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(engine) = kept.borrow_mut().take() {
        println!("kept {} entries", engine.take_log().len());
    }
    exit.report()
}

fn make(setup: &mut ljos::Setup<'_, ()>, root: &str) -> Result<ObjectId, ljos::SetupError> {
    setup
        .engine()
        .create_from_url(root, None, Vec::new())
        .map_err(|e| -> ljos::SetupError { e.to_string().into() })
}
