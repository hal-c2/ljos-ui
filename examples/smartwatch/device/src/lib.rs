//! The smartwatch as a device runs it: `examples/smartwatch`, compiled
//! into packs and into Rust when this crate is built (build.rs), loaded
//! into an engine with no JS engine, and drawn into a panel's lines by
//! `ljos_bare_ui`'s [`Screen`], which is the [`ljos_bare::Program`] a
//! board's firmware runs.
//!
//! The host sets the engine's clock and wall clock before [`load`]: with
//! no `std` the engine has neither, and the watch shows the time the host
//! gives it.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;

use ljos_bare_ui::{Screen, ScreenError};
use ljos_engine::{Engine, EngineError, MapSource, Value, Version};
use ljos_runtime::Time;
use thiserror::Error;

/// The program: every file `Main.ljos` reaches (build.rs).
pub static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/main.pack"));

/// `Ljos.Design`'s files, which the engine reads as a library when a type
/// of it is first looked up (build.rs).
pub static DESIGN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/design.pack"));

/// The glyphs the program draws, in each size and weight it writes
/// (build.rs).
pub static GLYPHS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/glyphs.bake"));

/// The bindings and handlers of both packs, compiled to Rust (build.rs).
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/compiled.rs"));
}

/// The round screen the watch is written for first: 454 by 454, which
/// `Main.ljos` takes as its own size. On a larger panel it sits in the
/// middle (see [`load`]).
pub const WIDTH: u16 = 454;
pub const HEIGHT: u16 = 454;

/// `Ljos.Design`'s module, as its `qmldir` names it.
const DESIGN_URI: &str = "Ljos.Design";

/// Why the watch did not load.
#[derive(Debug, Error)]
pub enum LoadError {
    #[error("the compiled code: {0}")]
    Compiled(EngineError),
    #[error("a pack: {0}")]
    Pack(EngineError),
    #[error("Ljos.Design: {0}")]
    Design(EngineError),
    #[error("Main: {0}")]
    Create(EngineError),
    #[error("placing the watch: {0}")]
    Place(EngineError),
    #[error(transparent)]
    Screen(#[from] ScreenError),
}

/// Loads the watch into `engine`, whose clock and wall clock the host has
/// set, at `now` on that clock, for a panel `width` by `height`.
///
/// The watch keeps its own size and sits in the panel's middle: a round
/// panel a little larger than the face (the 480-pixel one of a 2.1"
/// display) shows it whole, with the same margin all round. A smaller
/// panel shows its middle.
pub fn load(engine: Engine, now: Time, width: u16, height: u16) -> Result<Screen, LoadError> {
    ljos_bare_ui::register(&engine);
    // Before any text is made: a text reads its face from the bake when it
    // is created.
    // A bake that does not read is the screen's to refuse, as it refuses
    // it for drawing.
    ljos_bare_ui::text::set_glyphs(&engine, GLYPHS)
        .map_err(|e| LoadError::Screen(ScreenError::Glyphs(e)))?;
    // Before the files load: a file is matched to its code when it first
    // runs.
    engine
        .register_compiled(compiled::COMPILED)
        .map_err(LoadError::Compiled)?;
    engine.add_component_library(MapSource::from_static_pack(DESIGN).map_err(LoadError::Pack)?);
    for key in compiled::DESIGN_KEYS {
        engine
            .register_file_type(DESIGN_URI, Version::new(1, 0), key)
            .map_err(LoadError::Design)?;
    }
    engine.set_component_source(MapSource::from_static_pack(PACK).map_err(LoadError::Pack)?);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .map_err(LoadError::Create)?;
    // Before the screen shows it, so its first frame has it in place.
    for (name, panel, own) in [("x", width, WIDTH), ("y", height, HEIGHT)] {
        let margin = (i32::from(panel) - i32::from(own)) / 2;
        if margin != 0 {
            engine
                .write_by_name(root, name, Value::Real(f64::from(margin)))
                .map_err(LoadError::Place)?;
        }
    }
    Ok(Screen::new(engine, root, GLYPHS, width, height, now)?)
}
