//! Who is told that a scene made a new picture.
//!
//! A host with a screen knows when a picture reached it and says so
//! itself. A scene drawn with no screen (a test, an off-screen run) has
//! made its picture once the frame composed it, and the crate that knows
//! which windows a picture holds is above this one: it registers a hook,
//! and the scene asks what changed for it.

use std::cell::Cell;

use ljos_engine::{Engine, ObjectId};

use super::QuickScene;

/// What a frame's new picture shows, for a [`PictureMade`] hook.
pub struct Picture<'a> {
    pub(super) scene: &'a QuickScene,
}

impl Picture<'_> {
    /// The item the scene shows at its top.
    pub fn root(&self) -> Option<ObjectId> {
        self.scene.root
    }

    /// Tells this scene from the engine's others: an [`epoch`](Self::epoch)
    /// means something only in the scene that gave it.
    pub fn scene(&self) -> u64 {
        self.scene.id
    }

    /// Where the scene's changes stood when it composed this picture.
    pub fn epoch(&self) -> u64 {
        self.scene.tree.composed_epoch().unwrap_or(0)
    }

    /// Whether `item` is drawn in this picture: it is in the scene, and
    /// neither it nor anything above it is hidden.
    pub fn shows(&self, item: ObjectId) -> bool {
        let tree = &self.scene.tree;
        let mut at = self.scene.node_of(item);
        if at.is_none() {
            return false;
        }
        while let Some(id) = at {
            let Some(node) = tree.node(id) else {
                return false;
            };
            if node.is_pruned() {
                return false;
            }
            at = node.parent();
        }
        true
    }

    /// Whether what `item` and the items below it draw changed after
    /// `epoch`, an earlier picture's [`epoch`](Self::epoch). Changes
    /// elsewhere in the scene, in another window say, are not counted.
    pub fn changed_since(&self, item: ObjectId, epoch: u64) -> bool {
        self.scene
            .node_of(item)
            .and_then(|id| self.scene.tree.node(id))
            .is_some_and(|node| node.changed() > epoch)
    }
}

/// Told, during the frame, of each new picture a scene composed. It runs
/// no script there: what it has to say it says in a later turn.
pub type PictureMade = fn(&Engine, &Picture<'_>);

#[derive(Default)]
struct Hook(Cell<Option<PictureMade>>);

/// Tells `hook` of every new picture the engine's scenes compose. The
/// window types live above this crate; they say from it when a window
/// with no screen has been given a picture.
pub fn register_picture_made(engine: &Engine, hook: PictureMade) {
    engine.extension::<Hook>().0.set(Some(hook));
}

pub(super) fn tell(engine: &Engine, scene: &QuickScene) {
    if let Some(hook) = engine.extension::<Hook>().0.get() {
        hook(engine, &Picture { scene });
    }
}
