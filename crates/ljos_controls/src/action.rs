//! `Action` (QtQuick.Controls): something the user can do, which several
//! buttons and menu items can stand for.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-action.html; pinned
//! by `features/controls/action.feature`, `action-shortcut.feature` and
//! `action-group.feature`.
//!
//! A `shortcut` is a `Shortcut` (QtQuick) the action owns, made the first
//! time the action has a sequence, so that an action without one costs
//! the key handling nothing.

use std::cell::Cell;
use std::rc::Rc;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosObject, ObjectId, QtObject, Value, ljos_impl,
};
use ljos_quick::keys::{Shortcut, queue_shortcut_at, shortcut_ticket};

use crate::button::Icon;
use crate::util::check;

/// `Action`.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Templates", name = "Action", extends = QtObject)]
pub struct Action {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub text: Atom,
    #[ljos(group)]
    pub icon: Icon,
    #[ljos(notify)]
    pub checkable: bool,
    #[ljos(notify)]
    pub checked: bool,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub shortcut: Value,
    /// Where its `Shortcut` is among those that share its sequence: a
    /// declared action registers its sequence as it is made, before any
    /// declared `Shortcut`, which registers as it completes.
    #[ljos(skip)]
    queued: u64,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            text: Atom::EMPTY,
            icon: Icon::default(),
            checkable: false,
            checked: false,
            enabled: true,
            shortcut: Value::Undefined,
            queued: shortcut_ticket(),
        }
    }
}

fn source_of(v: &Value) -> Value {
    match v.as_object() {
        Some(o) => Value::Object(o),
        None => Value::Null,
    }
}

#[ljos_impl]
impl Action {
    /// The action was done, by `source` (a button) or by a script.
    #[ljos(signal)]
    fn triggered(source: Option<ObjectId>);
    /// A checkable action was checked or unchecked by being triggered.
    #[ljos(signal)]
    fn toggled(source: Option<ObjectId>);

    /// Does the action, unless it is disabled of its own (a disabled group
    /// does not stop a script, on qml6): a checkable one changes its
    /// `checked` first.
    #[ljos(invokable)]
    fn trigger(cx: &Cx, source: Value) -> Result<(), EngineError> {
        let e = cx.engine;
        if !crate::action_group::own_enabled(e, cx.this) {
            return Ok(());
        }
        let source = source_of(&source);
        // The checked action of an exclusive group stays checked.
        if e.untrack(|| cx.get(Action::CHECKABLE))?
            && !crate::action_group::keeps_checked(e, cx.this)
        {
            let on = e.untrack(|| cx.get(Action::CHECKED))?;
            cx.set(Action::CHECKED, !on)?;
            e.emit_by_name(cx.this, "toggled", std::slice::from_ref(&source))?;
        }
        if e.is_alive(cx.this) {
            e.emit_by_name(cx.this, "triggered", std::slice::from_ref(&source))?;
        }
        if e.is_alive(cx.this) {
            crate::action_group::triggered(e, cx.this)?;
        }
        Ok(())
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, this) = (cx.engine, cx.this);
        let made = Rc::new(Cell::new(false));
        let wanted =
            move |e: &Engine| has_sequence(&e.untrack(|| e.read(this, Action::SHORTCUT.index)));
        if wanted(e) {
            made.set(true);
            let queued = e.with(this, |a: &Action| a.queued)?;
            make_shortcut(e, this, queued)?;
        }
        e.watch(this, Action::SHORTCUT.index, move |e, _| {
            if !made.get() && wanted(e) {
                made.set(true);
                check(e, "shortcut", make_shortcut(e, this, shortcut_ticket()));
            }
        })?;
        Ok(())
    }

    /// Checks or unchecks a checkable action that is enabled of its own.
    #[ljos(invokable)]
    fn toggle(cx: &Cx, source: Value) -> Result<(), EngineError> {
        let e = cx.engine;
        let usable = crate::action_group::own_enabled(e, cx.this)
            && e.untrack(|| cx.get(Action::CHECKABLE))?;
        if !usable {
            return Ok(());
        }
        let on = e.untrack(|| cx.get(Action::CHECKED))?;
        cx.set(Action::CHECKED, !on)?;
        e.emit_by_name(cx.this, "toggled", &[source_of(&source)])
    }
}

/// Whether `shortcut` names keys: a text that is not blank, or a standard
/// key. An action declared with `shortcut: ""` or `null`, as a menu's or
/// a toolbar's often is until it is given one, makes no `Shortcut` yet.
fn has_sequence(shortcut: &Value) -> bool {
    match shortcut {
        Value::String(s) => !s.trim().is_empty(),
        Value::Int(_) | Value::Real(_) | Value::Enum(_) => true,
        _ => false,
    }
}

/// The `Shortcut` that stands for the action's `shortcut`, at place
/// `queued` among those of the same sequence: it follows the action's
/// sequence and `enabled`, and triggers the action, which is its own
/// source (as on qml6). Told of a press that several have, it triggers
/// too: on qml6 an action is not told it shares its sequence.
fn make_shortcut(e: &Engine, action: ObjectId, queued: u64) -> Result<(), EngineError> {
    let s = e.create_native_incomplete(Shortcut::default(), Some(action))?;
    queue_shortcut_at(e, s, queued);
    e.bind(s, Shortcut::SEQUENCE.index, move |e| {
        e.read(action, Action::SHORTCUT.index)
    })?;
    e.bind(s, Shortcut::ENABLED.index, move |e| {
        e.read(action, Action::ENABLED.index)
    })?;
    for signal in ["activated", "activatedAmbiguously"] {
        e.connect_by_name(s, signal, move |e, _| {
            if e.is_alive(action) {
                let r = e.invoke_by_name(action, "trigger", &[Value::Object(action)]);
                check(e, "shortcut", r.map(|_| ()));
            }
        })?;
    }
    e.complete(s)
}
