//! The smartwatch on the machine's own screen, with no window system.
//!
//! ```sh
//! cargo build --profile small --manifest-path examples/smartwatch/panel/Cargo.toml
//! ljos_example_smartwatch_panel                  # the first screen there is
//! ljos_example_smartwatch_panel /dev/dri/card1   # this one
//! ```
//!
//! It needs the display to itself: run it from a console, not from a
//! desktop. A finger is a finger, and a knob or a wheel the crown; Escape,
//! or a key that means back, is the watch's button.

use std::error::Error;
use std::path::Path;

use ljos_engine::Engine;
use ljos_example_smartwatch_device::load;
use ljos_panel::Panel;

fn main() -> Result<(), Box<dyn Error>> {
    let panel = match std::env::args_os().nth(1) {
        Some(device) => Panel::open_on(Path::new(&device))?,
        None => Panel::open()?,
    };
    for refused in panel.refused_inputs() {
        eprintln!("an input device is not heard: {refused}");
    }
    let engine = Engine::new();
    engine.set_clock(panel.clock());
    let (width, height) = panel.size();
    let mut watch = load(engine, panel.now(), width, height)?;
    panel.run(&mut watch)
}
