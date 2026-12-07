//! What a reload carries over a save: the state the user made, named
//! before any object is. In the runtime, not the compiler's crates: a
//! program that loads its compiler only when its user's first file comes
//! (docs/research/15-runtime-modules.md, step D4) still makes its first
//! objects knowing what a later reload keeps.

use ljos_engine::Engine;

/// Properties that hold what the user did rather than what the file says
/// although no script wrote them: a type's own code did, for the user. A
/// reload carries them ([`Engine::register_reload_state`]); a type with
/// state that is not one property implements [`ljos_engine::Migrate`]
/// instead.
///
/// (type or a type it derives from, property); an empty type is any type
/// with a property of that name. A name no registered type has costs
/// nothing.
pub const STATE_PROPERTIES: &[(&str, &str)] = &[
    // `setSource()` and a host's choice of page.
    ("Loader", "source"),
    // A click on a check box, a switch, a radio button.
    ("AbstractButton", "checked"),
    // What was typed and where the cursor stands.
    ("TextInput", "text"),
    ("TextInput", "cursorPosition"),
    ("TextEdit", "text"),
    ("TextEdit", "cursorPosition"),
    // How far the user scrolled.
    ("Flickable", "contentX"),
    ("Flickable", "contentY"),
    // The row, tab or page the user chose.
    ("", "currentIndex"),
    // A popup, dialog or menu the user opened.
    ("Popup", "visible"),
    // An animation `start()` set going, as a timer's running is kept.
    ("Animation", "running"),
];

/// Turns reload tracking on and names the state a reload carries. Before
/// any object is made: what was made earlier is unknown to a reload.
pub fn prepare(engine: &Engine) {
    engine.set_reload_tracking(true);
    // So that a saved picture is shown again by the images that show it.
    crate::ImageStore::of(engine).set_watching(true);
    for (ty, property) in STATE_PROPERTIES {
        engine.register_reload_state(ty, property);
    }
}
