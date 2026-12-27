//! The state types: `State`, `StateGroup`, and the changes a state is
//! made of.
//!
//! The objects only hold what QML wrote. What entering and leaving a
//! state does is in [`super::group`].

use ljos_engine::{
    Atom, Cx, Engine, EngineError, ForeignMember, LjosList, LjosObject, ObjectId, PropIndex,
    QtObject, Reset, Value, ljos_impl,
};

use super::group;

/// `State` (QtQuick): a name and the changes that make the state.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "State",
    extends = QtObject,
    default = "changes"
)]
pub struct State {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub name: Atom,
    /// While true the item is in this state, if no state before it in the
    /// list has a true `when` as well.
    #[ljos(notify)]
    pub when: bool,
    /// The state whose changes this one starts from.
    #[ljos(notify)]
    pub extend: Atom,
    #[ljos(list, holds = "StateOperation")]
    pub changes: LjosList,
}

#[ljos_impl]
impl State {
    /// A state is complete before the item it is a state of: the item's
    /// states start from the first of them that is.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        if let Some(owner) = cx
            .engine
            .owner(cx.this)
            .and_then(|o| holder(cx.engine, o, cx.this))
            && !group::is_deferred(cx.engine, owner)
        {
            group::attach(cx.engine, owner);
        }
        Ok(())
    }
}

/// The item or state group whose `states` hold `state`. It is the object
/// that declares the state, unless the state was given through an alias
/// (`cup.states: State {}`): then it is the aliased object, which the
/// declaring one owns.
fn holder(engine: &Engine, declarer: ObjectId, state: ObjectId) -> Option<ObjectId> {
    let holds = |o: ObjectId| {
        let Some([_, prop, _]) = group::owner_props(engine, o) else {
            return false;
        };
        match engine.untrack(|| engine.read(o, prop)) {
            Value::List(l) => l.iter().any(|v| v.as_object() == Some(state)),
            _ => false,
        }
    };
    if holds(declarer) {
        return Some(declarer);
    }
    // DECISION: an alias that leads out of the declaring object's own
    // tree is not followed; the search is bounded so a big tree costs
    // little.
    let mut queue = std::collections::VecDeque::from(engine.children(declarer));
    let mut seen = 0;
    while let Some(o) = queue.pop_front() {
        if holds(o) {
            return Some(o);
        }
        seen += 1;
        if seen >= 256 {
            break;
        }
        queue.extend(engine.children(o));
    }
    // A state not in any list yet still starts its declarer's states.
    group::owner_props(engine, declarer).map(|_| declarer)
}

/// `StateGroup` (QtQuick): states for what is not an item, or a second
/// set of them for one that is.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "StateGroup", extends = QtObject)]
pub struct StateGroup {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub state: Atom,
    #[ljos(notify, list, nulls, holds = "State")]
    pub states: LjosList,
    #[ljos(notify, list, holds = "Transition")]
    pub transitions: LjosList,
}

#[ljos_impl]
impl StateGroup {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        group::attach(cx.engine, cx.this);
        Ok(())
    }
}

/// What the changes of a state have in common: `State.changes` holds these
/// and nothing else. No file can make one.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "StateOperation", extends = QtObject, uncreatable)]
pub struct StateOperation {
    #[ljos(base)]
    pub object: QtObject,
}

/// `PropertyChanges` (QtQuick): values for properties of another object
/// while the state lasts.
///
/// What it is given are not properties of its own. The engine hands them
/// over as written ([`ljos_engine::Engine::register_foreign_members`]):
/// `width: 10` is of `target`, `box.width: 10` of the object with that id.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "PropertyChanges", extends = StateOperation)]
pub struct PropertyChanges {
    #[ljos(base)]
    pub operation: StateOperation,
    #[ljos(notify)]
    pub target: Option<ObjectId>,
    /// An expression is worked out once, when the state is entered,
    /// instead of being followed while the state lasts.
    #[ljos(notify)]
    pub explicit: bool,
    /// False: leaving the state leaves the properties as they are.
    #[ljos(notify)]
    pub restore_entry_values: bool,
    /// In the order written.
    #[ljos(skip)]
    pub(crate) members: Vec<ForeignMember>,
}

impl Default for PropertyChanges {
    fn default() -> Self {
        Self {
            operation: StateOperation::default(),
            target: None,
            explicit: false,
            restore_entry_values: true,
            members: Vec::new(),
        }
    }
}

/// `AnchorChanges` (QtQuick): other anchors for an item while the state
/// lasts.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "AnchorChanges", extends = StateOperation)]
pub struct AnchorChanges {
    #[ljos(base)]
    pub operation: StateOperation,
    #[ljos(notify, object = "Item")]
    pub target: Option<ObjectId>,
    #[ljos(group)]
    pub anchors: AnchorChangesAnchors,
    /// The lines that were taken back ([`LINE_RESET`]).
    #[ljos(skip)]
    pub(crate) taken: Vec<PropIndex>,
}

impl AnchorChanges {
    /// Whether `line` (`anchors.left` of the change) was given `undefined`
    /// as a value: the state takes that anchor off its target.
    pub(crate) fn takes_off(&self, line: PropIndex) -> bool {
        self.taken.contains(&line)
    }
}

/// `anchors.left = undefined`, from a script or as the value written in
/// the change. Taking a line back does not make it one the change does not
/// name: the state then takes the anchor off its target, also for a line
/// the change never named, and a state that is in force keeps the anchor
/// it has until it is entered again (measured on Qt 6.11). So the line is
/// remembered apart from its value, which a line nobody named has too.
const LINE_RESET: Reset = Reset::Custom {
    apply: |engine, change, line| {
        engine.with_mut::<AnchorChanges, _>(change, |c| {
            if !c.taken.contains(&line) {
                c.taken.push(line);
            }
        })?;
        engine.reset_to(change, line, Value::Undefined)
    },
    value: |_, _, _| Value::Undefined,
};

/// The `anchors` group of [`AnchorChanges`]. A line that was given
/// anything, `undefined` included, is one the state changes: `undefined`
/// takes the anchor off. The lines have no change signals, as in Qt.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "AnchorChangesAnchors", uncreatable)]
pub struct AnchorChangesAnchors {
    #[ljos(reset = LINE_RESET)]
    pub left: Value,
    #[ljos(reset = LINE_RESET)]
    pub right: Value,
    #[ljos(reset = LINE_RESET)]
    pub top: Value,
    #[ljos(reset = LINE_RESET)]
    pub bottom: Value,
    #[ljos(reset = LINE_RESET)]
    pub horizontal_center: Value,
    #[ljos(reset = LINE_RESET)]
    pub vertical_center: Value,
    #[ljos(reset = LINE_RESET)]
    pub baseline: Value,
}

/// `ParentChange` (QtQuick): another parent for an item while the state
/// lasts. The item stays where it is on screen unless the change says
/// where it goes.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "ParentChange", extends = StateOperation)]
pub struct ParentChange {
    #[ljos(base)]
    pub operation: StateOperation,
    #[ljos(notify, object = "Item")]
    pub target: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub parent: Option<ObjectId>,
    /// `undefined`, as the five below: not given.
    #[ljos(notify)]
    pub x: Value,
    #[ljos(notify)]
    pub y: Value,
    #[ljos(notify)]
    pub width: Value,
    #[ljos(notify)]
    pub height: Value,
    #[ljos(notify)]
    pub scale: Value,
    #[ljos(notify)]
    pub rotation: Value,
}

/// `StateChangeScript` (QtQuick): a statement that runs when the state is
/// entered, at its place among the changes.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "StateChangeScript", extends = StateOperation)]
pub struct StateChangeScript {
    #[ljos(base)]
    pub operation: StateOperation,
    /// What a `ScriptAction` of a transition names to run the script in
    /// its own time instead.
    #[ljos(notify)]
    pub name: Atom,
    /// Kept by the engine as a statement; the field holds nothing.
    #[ljos(notify)]
    pub script: Value,
}
