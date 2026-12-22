//! Who is told of the picture each frame of a scene composed.
//!
//! A host with a screen knows when a picture reached it and says so
//! itself. A scene drawn with no screen (a test, an off-screen run) has
//! made its picture once the frame composed it, and the crate that knows
//! which windows a picture holds is above this one: it registers a hook,
//! and the scene asks what changed for it.

use std::cell::Cell;

use ljos_engine::{Engine, ObjectId};

use super::QuickScene;

/// What a frame's picture holds, for a [`PictureMade`] hook.
pub struct Picture<'a> {
    pub(super) scene: &'a QuickScene,
}

impl std::fmt::Debug for Picture<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("scene", &self.scene.id)
            .field("root", &self.scene.root)
            .field("epoch", &self.epoch())
            .finish()
    }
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

    /// Whether `item` is one of this scene's: what it and the items below
    /// it draw is kept in this scene's tree, shown or not.
    pub fn holds(&self, item: ObjectId) -> bool {
        self.scene.node_of(item).is_some()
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

/// Told, during the frame, of the picture each frame of a scene composed,
/// a new one or the last again. It runs no script there: what it has to
/// say it says in a later turn.
pub type PictureMade = fn(&Engine, &Picture<'_>);

#[derive(Default)]
struct Hook(Cell<Option<PictureMade>>);

/// Tells `hook` of every picture the engine's scenes compose. The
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
