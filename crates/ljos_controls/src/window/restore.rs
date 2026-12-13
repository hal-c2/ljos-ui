//! `Window.restorationId`: a window that names itself comes back where it
//! was, as large as it was, maximized or full screen if it was, with what
//! the application kept of its own.
//!
//! What is kept goes in the application's settings file, one section a
//! window, so it is the same on every system and a test reads it back
//! without one. The application keeps its own state through two functions
//! it may declare on the window: `saveState()`, whose answer (anything
//! JSON can say) is kept when the window closes or the application ends
//! with it open, and `restoreState(state)`,
//! given it back when a window of that id is made again.

use std::rc::Rc;

use ljos_engine::{Engine, EngineError, ObjectId, Value, WriteKind};
use ljos_platform::{keep, kept, write_kept};
use ljos_quick::Item;

use super::{FULL_SCREEN, MAXIMIZED, WINDOWED, WinState, Window, put};
use crate::util::{check, num};

const X: &str = "x";
const Y: &str = "y";
const WIDTH: &str = "width";
const HEIGHT: &str = "height";
const VISIBILITY: &str = "visibility";
const STATE: &str = "state";

/// The window's `restorationId`, when it has one.
fn id(engine: &Engine, win: ObjectId) -> Option<String> {
    engine
        .untrack(|| engine.get(win, Window::RESTORATION_ID))
        .ok()
        .map(|id| id.to_string())
        .filter(|id| !id.is_empty())
}

/// The window's section in the settings file. The id is the
/// application's to choose, so a character that would end the section's
/// name or the line is written as `%` and its bytes in hex, and the file's
/// other sections stay as they are. A space is one of them: the file is
/// read with a section's name trimmed, so an id ending in one would come
/// back as another window's.
fn section(id: &str) -> String {
    let mut name = String::from("Restoration-");
    for c in id.chars() {
        if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
            name.push(c);
        } else {
            let mut bytes = [0; 4];
            for b in c.encode_utf8(&mut bytes).bytes() {
                name.push_str(&format!("%{b:02X}"));
            }
        }
    }
    name
}

fn number(engine: &Engine, section: &str, key: &str) -> Option<f64> {
    let n = kept(engine, section, key)?.to_number();
    n.is_finite().then_some(n)
}

/// Gives a window that names itself what was kept for it, and keeps what
/// it does from now on. The `Window.Visibility` it is to have when shown,
/// when that was kept.
pub(super) fn restore(
    engine: &Engine,
    win: ObjectId,
    st: &Rc<WinState>,
) -> Result<Option<i32>, EngineError> {
    let Some(id) = id(engine, win) else {
        return Ok(None);
    };
    let section = section(&id);
    let e = engine;
    if let (Some(x), Some(y)) = (number(e, &section, X), number(e, &section, Y)) {
        st.own(|| {
            put(e, win, Window::X.index, Value::Int(x as i32));
            put(e, win, Window::Y.index, Value::Int(y as i32));
        });
        st.placed.set(true);
    }
    for (key, prop) in [(WIDTH, Item::WIDTH.index), (HEIGHT, Item::HEIGHT.index)] {
        if let Some(v) = number(e, &section, key).filter(|v| *v > 0.0) {
            e.write(win, prop, Value::Real(v), WriteKind::Host)?;
        }
    }
    let shown = number(e, &section, VISIBILITY)
        .map(|v| v as i32)
        .filter(|v| [WINDOWED, MAXIMIZED, FULL_SCREEN].contains(v));
    if let Some(v) = shown {
        st.wanted.set(v);
    }
    if let Some(state) = kept(e, &section, STATE) {
        // Once everything the window holds is complete, as a handler of
        // `Component.onCompleted` would find it.
        e.call_at(e.now(), move |e| {
            if e.is_alive(win) && e.method_index(win, "restoreState").is_ok() {
                check(
                    e,
                    "Window.restoreState",
                    e.invoke_by_name(win, "restoreState", &[state]).map(drop),
                );
            }
        });
    }
    watch(e, win, section)?;
    Ok(shown)
}

/// Keeps the window's place and size while it is shown as itself, and how
/// it is shown; and what the application says of it when it hides.
fn watch(engine: &Engine, win: ObjectId, section: String) -> Result<(), EngineError> {
    let section = Rc::<str>::from(section);
    for (key, prop) in [
        (X, Window::X.index),
        (Y, Window::Y.index),
        (WIDTH, Item::WIDTH.index),
        (HEIGHT, Item::HEIGHT.index),
    ] {
        let section = section.clone();
        engine.watch(win, prop, move |e, v| {
            // Over the screen the window is not where it goes back to.
            if e.untrack(|| num(e, win, Window::VISIBILITY.index)) as i32 == WINDOWED {
                keep(e, &section, key, Value::Real(v.to_number()));
            }
        })?;
    }
    {
        let section = section.clone();
        engine.watch(win, Window::VISIBILITY.index, move |e, v| {
            let v = v.to_number() as i32;
            if [WINDOWED, MAXIMIZED, FULL_SCREEN].contains(&v) {
                keep(e, &section, VISIBILITY, Value::Int(v));
                if v == WINDOWED {
                    keep_frame(e, win, &section);
                }
            }
        })?;
    }
    engine.watch(win, Window::VISIBLE.index, move |e, v| {
        if !v.to_boolean() {
            save(e, win, &section);
        }
    })?;
    Ok(())
}

fn keep_frame(engine: &Engine, win: ObjectId, section: &str) {
    for (key, prop) in [
        (X, Window::X.index),
        (Y, Window::Y.index),
        (WIDTH, Item::WIDTH.index),
        (HEIGHT, Item::HEIGHT.index),
    ] {
        let v = engine.untrack(|| num(engine, win, prop));
        keep(engine, section, key, Value::Real(v));
    }
}

/// The window hides: what the application says of it is kept with the
/// rest, and all of it written.
fn save(engine: &Engine, win: ObjectId, section: &str) {
    say(engine, win, section);
    write_kept(engine);
}

/// The application ends with `win` shown: what it says of a window that
/// names itself is kept, as when the window closes. The caller writes.
pub(super) fn ending(engine: &Engine, win: ObjectId) {
    let shown = engine
        .untrack(|| engine.get(win, Window::VISIBLE))
        .unwrap_or(false);
    if shown && let Some(id) = id(engine, win) {
        say(engine, win, &section(&id));
    }
}

/// Keeps what the window's `saveState()` answers, when it declares one.
fn say(engine: &Engine, win: ObjectId, section: &str) {
    if engine.method_index(win, "saveState").is_ok() {
        match engine.invoke_by_name(win, "saveState", &[]) {
            Ok(Value::Undefined) => {}
            Ok(state) => keep(engine, section, STATE, state),
            Err(err) => check(engine, "Window.saveState", Err(err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::section;

    /// An id that would close the section's name or end its line leaves
    /// the rest of the application's settings file as it is.
    #[test]
    fn an_id_cannot_end_its_section() {
        assert_eq!(section("editor 2"), "Restoration-editor%202");
        assert_ne!(section("editor "), section("editor"));
        assert_eq!(section("a]b\n[c"), "Restoration-a%5Db%0A%5Bc");
    }
}
