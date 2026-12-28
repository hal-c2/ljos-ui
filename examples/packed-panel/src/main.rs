//! A program for a Linux screen with no window system, as `ljos bundle
//! --tier panel` builds it from one directory of Ljós files: they are
//! compiled to Rust when this crate is built (build.rs), and `ljos_panel`
//! gives it the machine's screen, input devices and clock.
//!
//! ```sh
//! app                  # on the first screen there is
//! app /dev/dri/card1   # on this one
//! ```

#[cfg(target_os = "linux")]
mod app {
    use std::convert::Infallible;
    use std::error::Error;
    use std::path::Path;

    use ljos_bare_ui::{Screen, fit};
    use ljos_engine::{Engine, MapSource, Version, log_to_stderr};
    use ljos_panel::Panel;

    /// The glyphs the program draws, in each size and weight it writes.
    static GLYPHS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/glyphs.bake"));

    /// `MAIN`, every file the root reaches, and `DESIGN`, those of
    /// `Ljos.Design`, each a `static` of the program.
    #[allow(unused, clippy::all, clippy::pedantic)]
    mod files {
        include!(concat!(env!("OUT_DIR"), "/files.rs"));
    }

    /// The bindings and handlers of both.
    #[allow(unused, clippy::all, clippy::pedantic)]
    mod compiled {
        include!(concat!(env!("OUT_DIR"), "/compiled.rs"));
    }

    /// `Ljos.Design`'s module, as its `qmldir` names it.
    const DESIGN_URI: &str = "Ljos.Design";

    /// Runs until the process is ended, or says why it cannot.
    pub fn run() -> Result<Infallible, Box<dyn Error>> {
        let panel = match std::env::args_os().nth(1) {
            Some(device) => Panel::open_on(Path::new(&device))?,
            None => Panel::open()?,
        };
        for refused in panel.refused_inputs() {
            eprintln!("an input device is not heard: {refused}");
        }
        let engine = Engine::new();
        engine.set_log_handler(log_to_stderr);
        // A deadline means the same to the engine and to the wait.
        engine.set_clock(panel.clock());
        let (width, height) = panel.size();
        let mut screen = load(engine, &panel, width, height)?;
        panel.run(&mut screen)
    }

    fn load(
        engine: Engine,
        panel: &Panel,
        width: u16,
        height: u16,
    ) -> Result<Screen, Box<dyn Error>> {
        ljos_bare_ui::register(&engine);
        // Before any text is made: a text reads its face when it is
        // created.
        ljos_bare_ui::text::set_glyphs(&engine, GLYPHS)
            .map_err(|e| format!("the glyphs: {e:?}"))?;
        // Before the files load: a file is matched to its code when it
        // first runs.
        engine.register_compiled(compiled::COMPILED)?;
        engine.add_component_library(MapSource::from_placed(files::DESIGN));
        for (key, _) in files::DESIGN {
            engine.register_file_type(DESIGN_URI, Version::new(1, 0), key)?;
        }
        engine.set_component_source(MapSource::from_placed(files::MAIN));
        let root = engine.create_from_url(env!("LJOS_APP_ROOT"), None, Vec::new())?;
        fit(&engine, root, width, height)?;
        Ok(Screen::new(
            engine,
            root,
            GLYPHS,
            width,
            height,
            panel.now(),
        )?)
    }
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    let Err(why) = app::run();
    eprintln!("{why}");
    std::process::ExitCode::FAILURE
}

/// The screens and input devices it runs on are Linux's.
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("this program runs on Linux");
}
