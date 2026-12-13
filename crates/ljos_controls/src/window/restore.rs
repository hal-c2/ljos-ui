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
use std::time::Duration;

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
    if let Some(state) = kept(e, &section, STATE).and_then(|text| state_of(e, &text)) {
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
    watch(e, win, st, section)?;
    Ok(shown)
}

/// How long a window's place and size are to stay as they are before
/// they are kept. A system that zooms a window animates it through sizes
/// that are neither the one it leaves nor the screen's, each told as the
/// window still shown as itself, and says it is maximized only once the
/// last is drawn (AppKit's zoom does).
const SETTLE: Duration = Duration::from_millis(400);

/// Keeps the window's place and size while it is shown as itself, and how
/// it is shown; and what the application says of it when it hides.
///
/// A move or a resize is kept once the window has stayed where it is for
/// [`SETTLE`], not as it comes: what a maximize or a return from it passes
/// through on its way is not where the window goes back to. A change of
/// visibility to maximized or full screen in the meantime drops it.
fn watch(
    engine: &Engine,
    win: ObjectId,
    st: &Rc<WinState>,
    section: String,
) -> Result<(), EngineError> {
    let section = Rc::<str>::from(section);
    for prop in [
        Window::X.index,
        Window::Y.index,
        Item::WIDTH.index,
        Item::HEIGHT.index,
    ] {
        let section = section.clone();
        let st = st.clone();
        engine.watch(win, prop, move |e, _| {
            // Over the screen the window is not where it goes back to.
            if visibility(e, win) == WINDOWED {
                settle(e, win, &st, &section);
            }
        })?;
    }
    {
        let section = section.clone();
        let st = st.clone();
        engine.watch(win, Window::VISIBILITY.index, move |e, v| {
            let v = v.to_number() as i32;
            if [WINDOWED, MAXIMIZED, FULL_SCREEN].contains(&v) {
                keep(e, &section, VISIBILITY, Value::Int(v));
                if v == WINDOWED {
                    // Back from the screen: kept where it ends up.
                    settle(e, win, &st, &section);
                } else {
                    st.frame_moved.set(false);
                    if let Some(id) = st.frame_settle.take() {
                        e.cancel_call(id);
                    }
                }
            }
        })?;
    }
    let st = st.clone();
    engine.watch(win, Window::VISIBLE.index, move |e, v| {
        if !v.to_boolean() {
            save(e, win, &st, &section);
        }
    })?;
    Ok(())
}

/// The window moved: its frame is kept once it has stayed for [`SETTLE`].
fn settle(engine: &Engine, win: ObjectId, st: &Rc<WinState>, section: &Rc<str>) {
    st.frame_moved.set(true);
    if let Some(id) = st.frame_settle.take() {
        engine.cancel_call(id);
    }
    let (section, held) = (section.clone(), st.clone());
    let id = engine.call_at(engine.now() + SETTLE, move |e| {
        held.frame_settle.set(None);
        if e.is_alive(win) {
            keep_moved(e, win, &held, &section);
        }
    });
    st.frame_settle.set(Some(id));
}

fn visibility(engine: &Engine, win: ObjectId) -> i32 {
    engine.untrack(|| num(engine, win, Window::VISIBILITY.index)) as i32
}

/// A move or resize not kept yet is kept now: the window hides, or the
/// application ends, before the event that brought it is over.
fn keep_moved(engine: &Engine, win: ObjectId, st: &WinState, section: &str) {
    if let Some(id) = st.frame_settle.take() {
        engine.cancel_call(id);
    }
    if st.frame_moved.take() {
        keep_frame(engine, win, section);
    }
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
fn save(engine: &Engine, win: ObjectId, st: &WinState, section: &str) {
    keep_moved(engine, win, st, section);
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
        let section = section(&id);
        if let Some(st) = super::state_of(engine, win) {
            keep_moved(engine, win, &st, &section);
        }
        say(engine, win, &section);
    }
}

/// Keeps what the window's `saveState()` answers, when it declares one.
fn say(engine: &Engine, win: ObjectId, section: &str) {
    if engine.method_index(win, "saveState").is_ok() {
        match engine.invoke_by_name(win, "saveState", &[]) {
            Ok(Value::Undefined) => {}
            Ok(state) => match state_text(engine, &state) {
                Some(text) => keep(engine, section, STATE, Value::from(text.as_str())),
                None => check(
                    engine,
                    "Window.saveState",
                    Err(EngineError::Invoke(
                        "what saveState() answers is not something JSON can say".into(),
                    )),
                ),
            },
            Err(err) => check(engine, "Window.saveState", Err(err)),
        }
    }
}

/// The state as JSON text. It is kept as that text, not as the value: the
/// settings file writes a number or a boolean as bare text and reads that
/// back as a string, so `false` would come back as `"false"` after a
/// relaunch. Text reads back as itself, in this run and the next.
fn state_text(engine: &Engine, state: &Value) -> Option<String> {
    let stringify = engine.eval_js("JSON.stringify").ok()?;
    match engine.call_js(&stringify, std::slice::from_ref(state))? {
        Value::String(text) => Some(text.to_string()),
        _ => None,
    }
}

/// The state kept as [`state_text`] made.
fn state_of(engine: &Engine, kept: &Value) -> Option<Value> {
    let Value::String(text) = kept else {
        return None;
    };
    let parse = engine.eval_js("JSON.parse").ok()?;
    engine.call_js(&parse, &[Value::String(text.clone())])
}

#[cfg(test)]
mod tests {
    use ljos_engine::{Engine, Value};

    use super::{section, state_of, state_text};

    /// A state that is a number, a boolean or a string comes back as the
    /// same type: the file holds it as text, which reads back as itself.
    #[test]
    fn a_kept_state_keeps_its_type() {
        let engine = Engine::new();
        let back = |state: Value| {
            let text = state_text(&engine, &state).expect("JSON can say it");
            state_of(&engine, &Value::from(text.as_str())).expect("it parses")
        };
        assert!(matches!(back(Value::Bool(false)), Value::Bool(false)));
        let n = back(Value::Int(42));
        assert!(
            !matches!(n, Value::String(_)) && n.to_number() == 42.0,
            "{n:?}"
        );
        assert!(matches!(back(Value::Null), Value::Null));
        let s = back(Value::from("42"));
        assert!(matches!(&s, Value::String(t) if t == "42"), "{s:?}");
    }

    /// An id that would close the section's name or end its line leaves
    /// the rest of the application's settings file as it is.
    #[test]
    fn an_id_cannot_end_its_section() {
        assert_eq!(section("editor 2"), "Restoration-editor%202");
        assert_ne!(section("editor "), section("editor"));
        assert_eq!(section("a]b\n[c"), "Restoration-a%5Db%0A%5Bc");
    }
}
