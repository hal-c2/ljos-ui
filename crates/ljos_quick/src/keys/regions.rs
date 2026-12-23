//! F6 and Shift+F6: the keyboard goes from one part of a window to the
//! next, as WAI-ARIA's keyboard practice has it for a modeless dialog or a
//! pane beside the content. The parts are the window's content and every
//! shown popup of its layer, stacked (a region of notifications, a
//! palette), whether or not it took the keyboard; with a modal popup
//! shown, only it and the popups above it ([`crate::layer::regions`] and
//! the overlay's [`crate::LayerRegions`]). Tab stays inside each. Entering
//! a part gives the keyboard back to where it was when it last left, else
//! to its first Tab stop.

use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::{Engine, ObjectId};

use super::key;
use crate::focus::{FocusReason, tab, tree as focus};
use crate::input::{KeyEvent, Modifiers};

/// Where the keyboard was in each part when it last left it.
#[derive(Default)]
struct Left {
    by_region: RefCell<HashMap<ObjectId, ObjectId>>,
}

/// Forward for F6, back for Shift+F6; `None` for any other key.
pub(super) fn direction(ev: &KeyEvent) -> Option<bool> {
    let other = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    (ev.key == key::F6 && !ev.modifiers.intersects(other))
        .then(|| !ev.modifiers.contains(Modifiers::SHIFT))
}

/// Moves the keyboard to the next part of the window under `root` from
/// the one `item` (the focused item) is in. False when there is no other
/// part with somewhere to go.
pub(super) fn cycle(
    engine: &Engine,
    root: ObjectId,
    item: Option<ObjectId>,
    forward: bool,
) -> bool {
    // Of the window the keyboard is in, which may be drawn in another's.
    let root = item.map_or(root, |f| {
        engine.untrack(|| crate::layer::layer_top(engine, f))
    });
    let regions = crate::layer::regions(engine, root);
    if regions.len() < 2 {
        return false;
    }
    let here = item
        .and_then(|f| crate::layer::tab_scope(engine, f))
        .unwrap_or(root);
    let at = regions.iter().position(|r| *r == here);
    let left = engine.extension::<Left>();
    {
        let mut by_region = left.by_region.borrow_mut();
        by_region.retain(|r, f| engine.is_alive(*r) && engine.is_alive(*f));
        if let Some(f) = item {
            by_region.insert(here, f);
        }
    }
    let n = regions.len();
    for k in 1..n {
        let i = match (at, forward) {
            (Some(at), true) => (at + k) % n,
            (Some(at), false) => (at + n - k) % n,
            // From outside every part: the first, or the last, first.
            (None, true) => k - 1,
            (None, false) => n - k,
        };
        let region = regions[i];
        if region == here {
            continue;
        }
        let back = left
            .by_region
            .borrow()
            .get(&region)
            .copied()
            .filter(|f| still_in(engine, root, region, *f));
        let target = back.or_else(|| tab::target(engine, region, None, true));
        if let Some(target) = target {
            focus::force_active_focus(engine, target, FocusReason::Other);
            return true;
        }
    }
    false
}

/// Whether `item` is still a Tab stop of `region`.
fn still_in(engine: &Engine, root: ObjectId, region: ObjectId, item: ObjectId) -> bool {
    engine.is_alive(item)
        && crate::layer::tab_scope(engine, item).unwrap_or(root) == region
        && tab::is_stop(engine, region, item)
}
