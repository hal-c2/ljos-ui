//! `View3D`: the item a scene is shown in.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use ljos::item::kurbo::{Point, Rect, Size};
use ljos::item::ljos_3d::qml::{self, Piece, Read, SceneSync, Synced};
use ljos::item::ljos_3d::{Material, SceneSlot};
use ljos::item::scene3d::View3dOp;
use ljos::item::{DisplayListBuilder, ItemPaint, TextEngine};
use ljos::ljos_engine::NodeId as Effect;
use ljos::prelude::*;
use slotmap::Key;

use crate::source::EngineSource;

fn view_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "RenderMode",
        vec![
            ("Offscreen", 0),
            ("Underlay", 1),
            ("Overlay", 2),
            ("Inline", 3),
        ],
    )]
}

/// `View3D`: shows the nodes declared in it, through `camera` (or the
/// first camera in the scene), against `environment`.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "View3D", extends = Item, enums = view_enums)]
pub struct View3D {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify, object = "Camera")]
    pub camera: Option<ObjectId>,
    #[ljos(notify, object = "SceneEnvironment")]
    pub environment: Option<ObjectId>,
    /// Another tree of nodes shown as well as this view's own.
    #[ljos(notify, object = "Node")]
    pub import_scene: Option<ObjectId>,
    /// The root of the view's scene, which the nodes declared in the view
    /// are in, for what asks after a scene (a `PhysicsWorld`) and to make
    /// nodes in at run time. There from the view's completion on.
    #[ljos(notify, readonly, object = "Node")]
    pub scene: Option<ObjectId>,
    /// Kept: every mode is drawn in paint order, as `Offscreen` is.
    #[ljos(notify, enumeration = "RenderMode")]
    pub render_mode: i32,
    /// The numbers of how this scene is drawn, made when first read.
    #[ljos(notify, readonly, object = "RenderStats")]
    pub render_stats: Option<ObjectId>,
    /// The scene last painted, kept while nothing it was read from
    /// changes so that its picture is not drawn again.
    #[ljos(skip)]
    last: RefCell<SceneSlot>,
    /// The scene, kept and patched where its objects change.
    #[ljos(skip)]
    sync: Rc<Kept>,
}

/// What a test runs after each piece is read.
#[cfg(test)]
pub(crate) type ReadHook = Rc<dyn Fn(&Engine, Piece<ObjectId>)>;

/// A view's scene and the tracking of each of its pieces: an object's
/// change reads that object again and patches its nodes, not the scene.
#[derive(Default)]
struct Kept {
    scene: RefCell<SceneSync<ObjectId>>,
    /// Each piece's reads, told rather than run when they change.
    effects: RefCell<HashMap<Piece<ObjectId>, Effect>>,
    /// Pieces whose reads changed since the last paint.
    dirty: RefCell<Vec<Piece<ObjectId>>>,
    /// Reads the tracking ran and the paint has not taken yet.
    fresh: RefCell<HashMap<Piece<ObjectId>, Read<ObjectId>>>,
    /// While the paint reads: a run then is one it asked for.
    syncing: Cell<bool>,
    /// A paint was asked for and has not come yet.
    asked: Cell<bool>,
    /// What the pieces' materials read.
    materials: Materials,
    /// Run after each piece is read: a test's stand-in for a read that
    /// writes what another piece reads.
    #[cfg(test)]
    reading: RefCell<Option<ReadHook>>,
}

impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept")
            .field("pieces", &self.effects.borrow().len())
            .field("dirty", &self.dirty.borrow().len())
            .field("materials", &self.materials.effects.borrow().len())
            .finish()
    }
}

/// Each material a view's pieces draw with, read once and kept until a
/// read of it changes. A model is read again with its materials when it
/// moves; these have not changed, and a material is some forty reads.
#[derive(Default)]
struct Materials {
    /// What each material read: `None` leaves its parts out (snippets
    /// that make no program).
    got: RefCell<HashMap<ObjectId, Option<Material>>>,
    /// Each material's reads, told rather than run when they change.
    effects: RefCell<HashMap<ObjectId, Effect>>,
    /// The pieces that read each material, read again when it changes.
    users: RefCell<HashMap<ObjectId, HashSet<Piece<ObjectId>>>>,
    /// The materials each piece read the last time it was read.
    uses: RefCell<HashMap<Piece<ObjectId>, Vec<ObjectId>>>,
    /// The material whose reads a lookup is running: a run of another's
    /// is the graph's own.
    looking: Cell<Option<ObjectId>>,
    /// The reads of materials no piece reads any more, to be disposed
    /// once the paint is not in the middle of a read.
    unused: RefCell<Vec<Effect>>,
}

impl Materials {
    fn used(&self, m: ObjectId, piece: Piece<ObjectId>) {
        self.users.borrow_mut().entry(m).or_default().insert(piece);
        let mut uses = self.uses.borrow_mut();
        let of = uses.entry(piece).or_default();
        if !of.contains(&m) {
            of.push(m);
        }
    }

    /// `piece` no longer reads the materials of `before` it has not read
    /// again; one nobody reads is let go.
    fn unused_by(&self, piece: Piece<ObjectId>, before: Vec<ObjectId>) {
        // Most pieces (cameras, lights, nodes) read no material.
        if before.is_empty() {
            return;
        }
        let uses = self.uses.borrow();
        let now = uses.get(&piece).map(Vec::as_slice).unwrap_or_default();
        let mut users = self.users.borrow_mut();
        for m in before.into_iter().filter(|m| !now.contains(m)) {
            let Some(of) = users.get_mut(&m) else {
                continue;
            };
            of.remove(&piece);
            if of.is_empty() {
                users.remove(&m);
                self.got.borrow_mut().remove(&m);
                if let Some(n) = self.effects.borrow_mut().remove(&m) {
                    self.unused.borrow_mut().push(n);
                }
            }
        }
    }
}

/// A piece of a view being read: what [`EngineSource`] reads its materials
/// through.
#[derive(Clone, Copy)]
pub(crate) struct Reading<'k> {
    kept: &'k Rc<Kept>,
    piece: Piece<ObjectId>,
}

impl Reading<'_> {
    /// The material `m` as the view's piece draws it: what it read last
    /// time, unless a read of it changed since.
    pub(crate) fn material(self, e: &Engine, view: ObjectId, m: ObjectId) -> Option<Material> {
        let kept = self.kept;
        let ms = &kept.materials;
        ms.used(m, self.piece);
        if let Some(got) = ms.got.borrow().get(&m) {
            return got.clone();
        }
        let was = ms.looking.replace(Some(m));
        let known = ms.effects.borrow().get(&m).copied();
        match known.filter(|n| e.graph().is_alive(*n)) {
            Some(n) => e.graph().run_effect_now(n),
            None => {
                let run = Rc::downgrade(kept);
                let told = Rc::downgrade(kept);
                let weak = e.downgrade();
                // In the view's scope, as the pieces' are: a material that
                // goes is a source that went, and its read runs again.
                let made = e.effect_told_in(
                    view,
                    move |e| {
                        let Some(kept) = run.upgrade() else {
                            return;
                        };
                        let got = qml::material(&EngineSource::new(e), view, m);
                        let ms = &kept.materials;
                        ms.got.borrow_mut().insert(m, got);
                        // Run by the graph itself: what its pieces drew
                        // with is not this.
                        if ms.looking.get() != Some(m) {
                            kept.stale(e, view, m);
                        }
                    },
                    move || {
                        if let (Some(kept), Some(e)) = (told.upgrade(), weak.upgrade()) {
                            kept.materials.got.borrow_mut().remove(&m);
                            kept.stale(&e, view, m);
                        }
                    },
                );
                if let Ok(n) = made {
                    ms.effects.borrow_mut().insert(m, n);
                    // Run at once only when the graph was idle.
                    if !ms.got.borrow().contains_key(&m) {
                        e.graph().run_effect_now(n);
                    }
                }
            }
        }
        ms.looking.set(was);
        let got = ms.got.borrow().get(&m).cloned();
        got.unwrap_or_else(|| e.untrack(|| qml::material(&EngineSource::new(e), view, m)))
    }
}

impl Kept {
    /// The pieces that drew with the material `m` read it again: what they
    /// drew it with is stale.
    fn stale(&self, e: &Engine, view: ObjectId, m: ObjectId) {
        let users: Vec<_> = self
            .materials
            .users
            .borrow()
            .get(&m)
            .map(|u| u.iter().copied().collect())
            .unwrap_or_default();
        if users.is_empty() {
            return;
        }
        let mut fresh = self.fresh.borrow_mut();
        for piece in &users {
            fresh.remove(piece);
        }
        drop(fresh);
        self.dirty.borrow_mut().extend(users);
        if !self.syncing.get() {
            self.ask(e, view);
        }
    }

    /// `piece` read now, its materials through what the view kept of them.
    fn read_piece(
        self: &Rc<Self>,
        e: &Engine,
        view: ObjectId,
        piece: Piece<ObjectId>,
    ) -> Read<ObjectId> {
        let before = self
            .materials
            .uses
            .borrow_mut()
            .remove(&piece)
            .unwrap_or_default();
        #[cfg(test)]
        let was = crate::source::counts::VIEW_READING.replace(true);
        let source = EngineSource::reading(e, Reading { kept: self, piece });
        let r = qml::read(&source, view, piece);
        #[cfg(test)]
        crate::source::counts::VIEW_READING.set(was);
        self.materials.unused_by(piece, before);
        r
    }

    /// Disposes the reads of materials no piece reads any more.
    fn let_go(&self, e: &Engine) {
        let unused = std::mem::take(&mut *self.materials.unused.borrow_mut());
        e.graph().dispose_all(&unused);
    }

    /// Has the view painted again, once until it is.
    fn ask(&self, e: &Engine, view: ObjectId) {
        if !self.asked.replace(true) {
            ljos::item::repaint(e, view);
        }
    }

    /// Stops tracking the pieces no longer in the view.
    fn forget(&self, e: &Engine, gone: &[Piece<ObjectId>]) {
        if gone.is_empty() {
            return;
        }
        // A read the tracking ran in the pass that took its piece out has
        // nothing to patch: kept, it would be pending in every pass after.
        let mut fresh = self.fresh.borrow_mut();
        for piece in gone {
            fresh.remove(piece);
        }
        drop(fresh);
        for &piece in gone {
            let before = self.materials.uses.borrow_mut().remove(&piece);
            self.materials.unused_by(piece, before.unwrap_or_default());
        }
        let mut effects = self.effects.borrow_mut();
        let gone: Vec<Effect> = gone.iter().filter_map(|p| effects.remove(p)).collect();
        drop(effects);
        e.graph().dispose_all(&gone);
    }

    /// The read of `piece`: the one its tracking ran, or one run now. A
    /// piece seen for the first time is tracked from now on.
    fn read(self: &Rc<Self>, e: &Engine, view: ObjectId, piece: Piece<ObjectId>) -> Read<ObjectId> {
        let r = self.read_now(e, view, piece);
        #[cfg(test)]
        if let Some(hook) = self.reading.borrow().clone() {
            hook(e, piece);
        }
        r
    }

    fn read_now(
        self: &Rc<Self>,
        e: &Engine,
        view: ObjectId,
        piece: Piece<ObjectId>,
    ) -> Read<ObjectId> {
        if let Some(r) = self.fresh.borrow_mut().remove(&piece) {
            return r;
        }
        let known = self.effects.borrow().get(&piece).copied();
        match known.filter(|n| e.graph().is_alive(*n)) {
            Some(n) => e.graph().run_effect_now(n),
            None => {
                let run = Rc::downgrade(self);
                let told = Rc::downgrade(self);
                let weak = e.downgrade();
                let made = e.effect_told_in(
                    view,
                    move |e| {
                        let Some(kept) = run.upgrade() else {
                            return;
                        };
                        let r = kept.read_piece(e, view, piece);
                        kept.fresh.borrow_mut().insert(piece, r);
                        // Run by the graph itself (a scope thawed, a
                        // source went): the paint takes it.
                        if !kept.syncing.get() {
                            kept.ask(e, view);
                        }
                    },
                    move || {
                        if let (Some(kept), Some(e)) = (told.upgrade(), weak.upgrade()) {
                            // A read the tracking ran before this change
                            // is stale: the paint runs it again.
                            kept.fresh.borrow_mut().remove(&piece);
                            kept.dirty.borrow_mut().push(piece);
                            // Told while the paint reads: its next pass
                            // takes it, and one cut short asks itself.
                            if !kept.syncing.get() {
                                kept.ask(&e, view);
                            }
                        }
                    },
                );
                if let Ok(n) = made {
                    self.effects.borrow_mut().insert(piece, n);
                    // Run at once only when the graph was idle.
                    if !self.fresh.borrow().contains_key(&piece) {
                        e.graph().run_effect_now(n);
                    }
                }
            }
        }
        // Untracked: what the paint itself reads paints the whole scene
        // again.
        self.fresh
            .borrow_mut()
            .remove(&piece)
            .unwrap_or_else(|| e.untrack(|| self.read_piece(e, view, piece)))
    }
}

#[derive(Debug)]
struct Picture(Arc<View3dOp>);

impl ItemPaint for Picture {
    fn paint(&self, size: Size, _: &mut TextEngine, out: &mut DisplayListBuilder) {
        out.view3d(Rect::from_origin_size(Point::ORIGIN, size), self.0.clone());
    }
}

/// Reads the view's scene: the pieces of it whose reads changed since the
/// last paint, each tracked apart, so a change paints the view again and
/// is read alone.
pub(crate) fn read(e: &Engine, me: ObjectId) -> Rc<dyn ItemPaint> {
    use ljos::item::ljos_3d::stats;
    let clock = stats::Stopwatch::start();
    let synced = sync(e, me);
    stats::add_objects_read(synced.read as u64);
    // The view's own tracking paints it again, so nobody listens: the
    // slot only keeps the scene it drew while nothing changed.
    let scene = e
        .with(me, |v: &View3D| {
            v.last.borrow_mut().offer_shared(synced.scene)
        })
        .unwrap_or_default();
    // Reading the scene is renderStats' syncTime, the next frame's.
    stats::add_sync_seconds(clock.seconds());
    e.untrack(|| crate::lightmap::painted(e, me, &scene));
    Rc::new(Picture(Arc::new(View3dOp {
        key: me.data().as_ffi(),
        scene,
    })))
}

/// Brings the view's kept scene up to date with the pieces that changed.
pub(crate) fn sync(e: &Engine, me: ObjectId) -> Synced<ObjectId> {
    // Only a View3D is painted by this, so the read does not fail.
    let kept = e.with(me, |v: &View3D| v.sync.clone()).unwrap_or_default();
    kept.syncing.set(true);
    kept.asked.set(false);
    let pending = || {
        let mut changed = std::mem::take(&mut *kept.dirty.borrow_mut());
        changed.extend(kept.fresh.borrow().keys().copied());
        changed
    };
    let mut synced = kept
        .scene
        .borrow_mut()
        .sync(pending(), |piece| kept.read(e, me, piece));
    kept.forget(e, &synced.gone);
    // A read can run what was waiting in the graph (a LodManager that
    // follows the camera just read), whose writes tell other pieces while
    // the paint is under way: they are patched in this paint, not left
    // for one that may show a scene half of which changed. A chain of them
    // longer than the passes is cut short and painted again (a loop the
    // graph breaks itself).
    for _ in 0..PASSES {
        let changed = pending();
        if changed.is_empty() {
            break;
        }
        let more = kept
            .scene
            .borrow_mut()
            .sync(changed, |piece| kept.read(e, me, piece));
        // Each pass's: a piece gone in one may be back in the next.
        kept.forget(e, &more.gone);
        synced.read += more.read;
        synced.changed |= more.changed;
        synced.gone.extend(more.gone);
        synced.scene = more.scene;
    }
    kept.syncing.set(false);
    kept.let_go(e);
    let quiet = kept.dirty.borrow().is_empty() && kept.fresh.borrow().is_empty();
    if !quiet {
        kept.asked.set(false);
        kept.ask(e, me);
    }
    #[cfg(debug_assertions)]
    if quiet && let Some(drift) = e.untrack(|| kept.scene.borrow().drift(&EngineSource::new(e), me))
    {
        panic!("the scene patched is not the one built anew: patched, then built: {drift}");
    }
    synced
}

/// How many times a paint patches again what its own reads changed.
pub(crate) const PASSES: usize = 8;

/// Whether the view has pieces left to read: what a paint cut short
/// leaves for the next.
pub(crate) fn unsettled(e: &Engine, me: ObjectId) -> bool {
    e.with(me, |v: &View3D| {
        !v.sync.dirty.borrow().is_empty() || !v.sync.fresh.borrow().is_empty()
    })
    .unwrap_or(false)
}

/// Whether the view asked to be painted again and has not been.
#[cfg(test)]
pub(crate) fn asked(e: &Engine, me: ObjectId) -> bool {
    e.with(me, |v: &View3D| v.sync.asked.get()).unwrap_or(false)
}

/// Runs `hook` after each piece of the view is read, `None` for none.
#[cfg(test)]
pub(crate) fn on_read(e: &Engine, me: ObjectId, hook: Option<ReadHook>) {
    let _ = e.with(me, |v: &View3D| *v.sync.reading.borrow_mut() = hook);
}

/// Keeps `piece`'s read as of now for the paint, as the graph does when it
/// runs a piece's tracking by itself.
#[cfg(test)]
pub(crate) fn hold_read(e: &Engine, me: ObjectId, piece: Piece<ObjectId>) {
    let kept = e.with(me, |v: &View3D| v.sync.clone()).unwrap_or_default();
    let r = e.untrack(|| kept.read_piece(e, me, piece));
    kept.fresh.borrow_mut().insert(piece, r);
}

/// How many materials the view keeps the reads of.
#[cfg(test)]
pub(crate) fn materials_kept(e: &Engine, me: ObjectId) -> usize {
    e.with(me, |v: &View3D| v.sync.materials.effects.borrow().len())
        .unwrap_or(0)
}

/// The view's size in logical pixels: what a point of it is measured in.
pub(crate) fn size(e: &Engine, view: ObjectId) -> (f32, f32) {
    let w = ljos::item::prop(e, view, Item::WIDTH);
    let h = ljos::item::prop(e, view, Item::HEIGHT);
    (w as f32, h as f32)
}
