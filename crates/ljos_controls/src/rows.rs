//! Where the rows of a menu and of a combo box's popup live.
//!
//! A content item that is a view (the Basic style's `ListView`) shows the
//! rows of the control's model itself. Any other content item holds the
//! rows as children, which the control then puts there: of what the item
//! scrolls when it is a `Flickable`, of the item itself otherwise.

use ljos_engine::{Engine, ObjectId};
use ljos_quick::{Repeater, flickable};

/// The item the rows are children of: what `content` scrolls, or
/// `content` itself where it does not scroll.
pub(crate) fn home(engine: &Engine, content: ObjectId) -> ObjectId {
    flickable::content_item(engine, content).unwrap_or(content)
}

/// What `repeater` has made so far, each with the row it shows. A row may
/// have nothing to show it (a `DelegateChooser` with no choice for it), so
/// what is counted here is the rows, not what they made.
pub(crate) fn made_by(engine: &Engine, repeater: ObjectId) -> Vec<(usize, ObjectId)> {
    let made = engine.with::<Repeater, _>(repeater, |r| {
        let rows = r.delegates()?;
        let row = |at| Some((at, rows.object_at(at)?));
        Some((0..rows.count()).filter_map(row).collect())
    });
    made.ok().flatten().unwrap_or_default()
}
