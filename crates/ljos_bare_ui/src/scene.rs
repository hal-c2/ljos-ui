//! The scene: an item tree mirrored into `ljos_render`'s render tree,
//! composed into frames, and drawn by T (the 16-bit tile renderer) one band
//! of panel lines at a time.
//!
//! Each item shown has a render node and up to three effects of its own,
//! which die with it: where it is (place, size, opacity, clip), which items
//! are in it (its `children`, in order), and what it paints. An effect runs
//! only when what it read changes, so a still scene costs nothing; what
//! changed is gathered until the host asks for a frame ([`Scene::frame`]),
//! and only the pixels that look different are drawn again.

use alloc::boxed::Box;
use alloc::rc::{Rc, Weak};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{Engine, EngineError, LjosType, MetaObject, ObjectId, Value, WeakEngine};
use ljos_render::kurbo::{Affine, Rect, Size};
use ljos_render::{
    ClipSpec, DisplayListBuilder, FrameSnapshot, FrameView, GlyphMasks, ImageHandle, NodeId,
    PixelRect, RenderTree, Rgb565Target, TileRenderer, TileStats, frame_damage,
};
use ljos_runtime::slots::SecondaryTable;

use crate::FxHashMap;
use crate::budget::{Owner, PictureBudget, Room};
use crate::effect::{self, Glow, GlowMemory, MaskMaker, MultiEffect};
use crate::item::{Item, LayerProps, transform_origin};
use crate::layer::{self, Layers};

/// What paints an item of one type: draws `obj` at `size` into its own
/// display list. It runs in an effect, so what it reads is followed.
pub type Painter = fn(&Engine, ObjectId, Size, &mut DisplayListBuilder);

/// What clips an item's children to its shape, when `clip` is set and the
/// shape is not its box (a rounded rectangle): the radii at `size`.
pub type Corners = fn(&Engine, ObjectId, Size) -> [f32; 4];

/// A type's painter, and the corners its clip keeps.
#[derive(Clone, Copy)]
pub struct Kind {
    pub meta: &'static MetaObject,
    pub paint: Painter,
    pub corners: Option<Corners>,
}

impl core::fmt::Debug for Kind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Kind")
            .field("type", &self.meta.name)
            .finish()
    }
}

/// Why the scene did not start or draw.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    #[error("the scene's effects: {0}")]
    Effect(EngineError),
    #[error("the band does not fit the panel: {0:?}")]
    Target(ljos_render::TileError),
}

/// One item shown: its node, its effects, and the items in it as last read.
#[derive(Debug)]
struct Shown {
    node: NodeId,
    effects: Vec<ljos_engine::NodeId>,
    kids: Vec<ObjectId>,
}

#[derive(Debug)]
struct State {
    tree: RenderTree,
    /// By item. Each is a block of its own, so the table over them, which
    /// has a place for every object of the program, is a word apiece.
    shown: SecondaryTable<ObjectId, Box<Shown>>,
    /// Something in the tree changed since the last frame.
    changed: bool,
    last: Option<Arc<FrameSnapshot>>,
    frames: u64,
    /// The `MultiEffect`s shown, whose shadows are brought up to date
    /// before a frame is composed. Boxed, since one is 770 bytes
    /// on a 32-bit device and a map keeps places it has no entry for.
    glows: FxHashMap<ObjectId, Box<Glow>>,
    masks: MaskMaker,
    /// Hidden copies of the layers something samples, by item: they say
    /// when what the item paints changed ([`crate::layer`]).
    layers: FxHashMap<ObjectId, NodeId>,
}

/// The scene of one root item on a panel `width` by `height` pixels.
pub struct Scene {
    state: Rc<RefCell<State>>,
    /// Told when a layer's picture is new, so what samples it paints again.
    engine: WeakEngine,
    kinds: Rc<[Kind]>,
    root: ObjectId,
    width: u16,
    height: u16,
}

impl core::fmt::Debug for Scene {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Scene")
            .field("root", &self.root)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl Scene {
    /// Shows `root` and everything in it, painting each item by the first
    /// of `kinds` its type is made from (most derived first).
    pub fn new(
        engine: &Engine,
        root: ObjectId,
        kinds: Vec<Kind>,
        width: u16,
        height: u16,
    ) -> Result<Self, SceneError> {
        let tree = RenderTree::new();
        let top = tree.root();
        let state = Rc::new(RefCell::new(State {
            tree,
            shown: SecondaryTable::new(),
            changed: true,
            last: None,
            frames: 0,
            glows: FxHashMap::default(),
            masks: MaskMaker::default(),
            layers: FxHashMap::default(),
        }));
        let kinds: Rc<[Kind]> = kinds.into();
        let weak = Rc::downgrade(&state);
        engine.on_destroyed(move |e, gone| {
            if let Some(state) = weak.upgrade() {
                let budget = e.extension::<PictureBudget>();
                for &obj in gone {
                    hide(e, &state, obj);
                    e.extension::<Layers>().gone(obj, &budget);
                }
            }
        });
        attach(engine, &state, &kinds, root, top, 0).map_err(SceneError::Effect)?;
        Ok(Self {
            state,
            engine: engine.downgrade(),
            kinds,
            root,
            width,
            height,
        })
    }

    /// The root item.
    pub fn root(&self) -> ObjectId {
        self.root
    }

    /// How many items are shown.
    pub fn len(&self) -> usize {
        self.state.borrow().shown.len()
    }

    /// Whether nothing is shown.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The types it paints.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// Sets the bytes its offscreen pictures may hold together (layers'
    /// pictures, effects' pictures and the buffers they are made in), which
    /// starts at [`crate::DEFAULT_PICTURE_BYTES`]. At once, under the new
    /// budget: a layer's picture that still fits is kept, a frozen one too,
    /// and one that does not is refused; each effect lets its pictures go;
    /// and a lower budget lets the buffers pictures are made in go. In the
    /// next frame, in the order every frame takes, effects first and before
    /// each picture those in it: each effect's pictures are made again from
    /// what its source paints now, and the layers' pictures that were
    /// refused are taken again. So the pictures kept come first, then the
    /// effects', then the layers' taken anew that no effect draws. What the
    /// last frame still draws is counted until that frame is replaced, and
    /// what did not fit beside it is asked for again once it is
    /// ([`Self::frame_with`]). The same budget again changes nothing.
    pub fn set_picture_budget(&self, bytes: usize) {
        let Some(engine) = self.engine.upgrade() else {
            return;
        };
        let budget = engine.extension::<PictureBudget>();
        if budget.limit() == bytes {
            return;
        }
        let lower = bytes < budget.limit();
        budget.set_limit(bytes);
        let told = {
            let mut s = self.state.borrow_mut();
            let State {
                tree,
                glows,
                masks,
                layers: copies,
                ..
            } = &mut *s;
            for (obj, glow) in glows.iter_mut() {
                glow.let_go(tree, &budget);
                budget.release(Owner::Effect(*obj));
            }
            if lower {
                masks.trim();
            }
            budget.settle(Owner::Work, masks.work_bytes(), false);
            let (mut told, again) = engine.extension::<Layers>().revalidate(&engine);
            // Taken again from a fresh copy, which says what it paints
            // changed.
            for item in &again {
                if let Some(copy) = copies.remove(item) {
                    let _ = tree.remove(copy);
                }
            }
            told.extend(again);
            s.changed = true;
            told
        };
        // Out of the borrow: what samples a picture paints again with it,
        // or with its colour.
        for item in told {
            let _ = engine.notify(item, LayerProps::get().enabled);
        }
    }

    /// What its offscreen pictures may hold together, and hold.
    pub fn picture_budget(&self) -> Option<Rc<PictureBudget>> {
        Some(self.engine.upgrade()?.extension::<PictureBudget>())
    }

    /// What the shadows of its `MultiEffect`s hold.
    pub fn glow_memory(&self) -> GlowMemory {
        let s = self.state.borrow();
        let mut memory = GlowMemory {
            buffers: s.masks.bytes(),
            made: s.masks.made,
            ..GlowMemory::default()
        };
        for glow in s.glows.values() {
            glow.count(&mut memory);
        }
        memory
    }

    /// Composes what changed since the last frame into a new one and says
    /// which pixels look different: none when nothing changed, the whole
    /// panel the first time. Its effects' pictures are drawn by a renderer
    /// of the scene's own, which has no glyphs: text in an effect's source
    /// is left out of them ([`Self::frame_with`] draws it).
    pub fn frame(&self) -> Vec<PixelRect> {
        let mut own = self.state.borrow_mut().masks.take_renderer();
        let damage = self.frame_with(&mut own);
        self.state.borrow_mut().masks.keep_renderer(own);
        damage
    }

    /// [`Self::frame`], with the pictures of its effects drawn by
    /// `renderer`, the one that draws the panel, with its glyphs. Its
    /// background is put back.
    ///
    /// A picture refused while the frame before still held pictures let
    /// go, which this one replaces, is asked for again, and the frame
    /// composed again with it: what it did not fit beside is freed by then.
    /// So is the picture around it, which has it in it now and may itself
    /// fit only beside less than its own last picture. That ends with the
    /// first time nothing is freed or the same pictures are refused again,
    /// and at the latest after as many times as there are pictures.
    pub fn frame_with<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) -> Vec<PixelRect> {
        let Some(engine) = self.engine.upgrade() else {
            return self.pass(renderer);
        };
        let budget = engine.extension::<PictureBudget>();
        // Only what this frame frees asks again.
        budget.take_freed();
        engine.extension::<Layers>().next_frame();
        let mut damage = self.pass(renderer);
        let mut pictures = self.pictures(&engine);
        let mut refused = budget.refusals();
        while pictures > 0 && self.ask_again(&engine) {
            pictures -= 1;
            damage.extend(self.pass(renderer));
            let still = budget.refusals();
            if still == refused {
                break;
            }
            refused = still;
        }
        damage
    }

    /// How many effects and sampled layers it has.
    fn pictures(&self, engine: &Engine) -> usize {
        engine.extension::<Layers>().wanted().len() + self.state.borrow().glows.len()
    }

    /// Lets each picture refused ask again when composing the frame freed
    /// what the frame before held. Whether any does.
    fn ask_again(&self, engine: &Engine) -> bool {
        let budget = engine.extension::<PictureBudget>();
        if budget.take_freed() == 0 || budget.refused() == 0 {
            return false;
        }
        let told = engine.extension::<Layers>().ask_again();
        let asked = {
            let mut s = self.state.borrow_mut();
            let mut asked = !told.is_empty();
            for glow in s.glows.values_mut() {
                asked |= glow.ask_again();
            }
            s.changed |= asked;
            asked
        };
        // Out of the borrow: what samples a copy refused paints again.
        for item in told {
            let _ = engine.notify(item, LayerProps::get().enabled);
        }
        asked
    }

    /// Brings the pictures up to date and composes what changed into a
    /// frame. The pixels that look different from the frame before.
    fn pass<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) -> Vec<PixelRect> {
        self.make_pictures(renderer);
        self.release_orphans();
        let mut s = self.state.borrow_mut();
        if !s.changed {
            return Vec::new();
        }
        s.changed = false;
        s.frames += 1;
        let frame = s.frames;
        let view = Rect::new(0.0, 0.0, f64::from(self.width), f64::from(self.height));
        let now = s.tree.compose(view, frame);
        let (w, h) = (u32::from(self.width), u32::from(self.height));
        let damage = match &s.last {
            Some(before) => frame_damage(before, &now, 1.0, w, h),
            None => alloc::vec![PixelRect::whole(w, h)],
        };
        s.last = Some(now);
        drop(s);
        // What only the frame before drew goes with it.
        if let Some(engine) = self.engine.upgrade() {
            engine.extension::<PictureBudget>().prune();
        }
        damage
    }

    /// Lets go of the budget's count for an item no reader samples any more
    /// and an effect that is gone, whose pictures went with them.
    fn release_orphans(&self) {
        let Some(engine) = self.engine.upgrade() else {
            return;
        };
        let wanted = engine.extension::<Layers>().wanted();
        let s = self.state.borrow();
        engine
            .extension::<PictureBudget>()
            .retain(|owner| match owner {
                Owner::Layer(item) => wanted.binary_search(&item).is_ok(),
                Owner::Effect(obj) => s.glows.contains_key(&obj),
                Owner::Work => true,
            });
    }

    /// Brings each effect's pictures and each sampled layer's up to date,
    /// what a picture has in it before the picture ([`make_order`]). So one
    /// round makes each once, and a layer that is not live, which is taken
    /// once, has in it all that this frame can put there. Only pictures
    /// that draw each other in a ring take more: each round has one more of
    /// them inside another, and there are no more rounds than layers.
    fn make_pictures<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) {
        let Some(engine) = self.engine.upgrade() else {
            return;
        };
        if !self.state.borrow().changed {
            return;
        }
        self.let_unsampled_go(&engine);
        let layers = engine.extension::<Layers>();
        let wanted = layers.wanted();
        let (order, ring) = {
            let s = self.state.borrow();
            if wanted.is_empty() && s.glows.is_empty() {
                return;
            }
            make_order(&s.tree, &s.shown, &s.glows, &wanted, &layers.drawn())
        };
        let mut rounds = if ring { wanted.len().max(1) } else { 1 };
        while rounds > 0 {
            rounds -= 1;
            let mut took = false;
            for step in &order {
                match *step {
                    Make::Glow { obj, needed } => self.update_glow(&engine, obj, needed, renderer),
                    Make::Layer(item) => took |= self.take_layer(&engine, item, renderer),
                }
            }
            if !took {
                return;
            }
        }
    }

    /// Lets go of the copies of layers nothing samples any more, and of the
    /// pictures of those no longer enabled.
    fn let_unsampled_go(&self, engine: &Engine) {
        let layers = engine.extension::<Layers>();
        let budget = engine.extension::<PictureBudget>();
        for item in layers.wanted() {
            if !layer::enabled(engine, item) {
                layers.forget(item, &budget);
            }
        }
        let mut s = self.state.borrow_mut();
        let State {
            tree,
            layers: copies,
            ..
        } = &mut *s;
        copies.retain(|item, copy| {
            let keep = layers.is_sampled(*item);
            if !keep {
                let _ = tree.remove(*copy);
                budget.release(Owner::Layer(*item));
            }
            keep
        });
    }

    /// Brings the pictures of the effect `obj` up to date with what it
    /// draws.
    fn update_glow<G: GlyphMasks>(
        &self,
        engine: &Engine,
        obj: ObjectId,
        needed: bool,
        renderer: &mut TileRenderer<G>,
    ) {
        let budget = engine.extension::<PictureBudget>();
        let mut s = self.state.borrow_mut();
        let State {
            tree,
            shown,
            glows,
            masks,
            ..
        } = &mut *s;
        let Some(glow) = glows.get_mut(&obj) else {
            return;
        };
        let node = |o: Option<ObjectId>| o.and_then(|o| shown.get(o)).map(|s| s.node);
        let (source, mask) = (node(glow.params.source), node(glow.params.mask_source));
        glow.update(engine, obj, tree, source, mask, masks, renderer, needed);
        budget.settle(Owner::Effect(obj), glow.bytes(), glow.is_refused());
        budget.settle(Owner::Work, masks.work_bytes(), false);
    }

    /// Takes the picture of the layer `item` when what it paints changed
    /// since it was last taken, and tells what samples it, which paints
    /// again at once: before the picture around it is taken, and before the
    /// frame is composed. One the budget does not hold is refused, and what
    /// samples it fills with its colour. Whether it was taken or refused.
    fn take_layer<G: GlyphMasks>(
        &self,
        engine: &Engine,
        item: ObjectId,
        renderer: &mut TileRenderer<G>,
    ) -> bool {
        let layers = engine.extension::<Layers>();
        // Not live: the picture of the first frame stays, whatever the item
        // paints since.
        if !layers.is_sampled(item) || (layers.has_from_before(item) && !layer::live(engine, item))
        {
            return false;
        }
        {
            let budget = engine.extension::<PictureBudget>();
            let mut s = self.state.borrow_mut();
            let State {
                tree,
                shown,
                masks,
                layers: copies,
                ..
            } = &mut *s;
            let Some(node) = shown.get(item).map(|s| s.node) else {
                return false;
            };
            let mut fresh = false;
            let copy = *copies.entry(item).or_insert_with(|| {
                fresh = true;
                let copy = tree.add_child(tree.root());
                tree.set_visible(copy, false);
                copy
            });
            let size = tree.node(node).map_or(Size::ZERO, |n| n.size());
            // Wanted: a reader asked for it first, asked again after
            // letting it go, or it was refused and may fit now.
            let differs = effect::copy_root(tree, node, copy, copy, size);
            if !differs && !fresh && !layers.is_wanted(item) {
                return false;
            }
            // The picture before is drawn over when nothing else holds it,
            // and counted while a reader or the last frame still draws it.
            let reuse = layers.retake(item, &budget);
            let mut room = Room::new(engine, Owner::Layer(item), "layer");
            let image = masks.layer_picture(tree, renderer, node, reuse, &mut room);
            let bytes = image.as_ref().map_or(0, ImageHandle::byte_len);
            budget.settle(Owner::Layer(item), bytes, room.is_refused());
            budget.settle(Owner::Work, masks.work_bytes(), false);
            if room.is_refused() {
                layers.refuse(item);
            } else {
                layers.put(item, image);
            }
        }
        // Out of the borrow, which a paint takes again.
        let _ = engine.notify(item, LayerProps::get().enabled);
        true
    }

    /// Draws panel lines `top..top + rows` of the last frame into `pixels`
    /// (`width` to a line), all of them: a band's buffer holds whatever the
    /// band before it drew.
    pub fn draw<G: GlyphMasks>(
        &self,
        renderer: &mut TileRenderer<G>,
        top: u16,
        rows: u16,
        pixels: &mut [u16],
    ) -> Result<TileStats, SceneError> {
        let s = self.state.borrow();
        let area = PixelRect {
            x: 0,
            y: u32::from(top),
            width: u32::from(self.width),
            height: u32::from(rows),
        };
        let mut target =
            Rgb565Target::new(pixels, usize::from(self.width), area).map_err(SceneError::Target)?;
        let Some(snapshot) = &s.last else {
            return Ok(TileStats::default());
        };
        Ok(renderer.render(&FrameView::new(snapshot, 1.0), &[area], &mut target))
    }
}

/// Shows `obj` as the `index`th child of render node `parent`, with the
/// items in it.
fn attach(
    engine: &Engine,
    state: &Rc<RefCell<State>>,
    kinds: &Rc<[Kind]>,
    obj: ObjectId,
    parent: NodeId,
    index: usize,
) -> Result<(), EngineError> {
    let node = {
        let mut s = state.borrow_mut();
        let node = s.tree.insert_child(parent, index);
        s.shown.insert(
            obj,
            Box::new(Shown {
                node,
                effects: Vec::new(),
                kids: Vec::new(),
            }),
        );
        s.changed = true;
        node
    };
    let kind = engine.untrack(|| kinds.iter().find(|k| engine.inherits(obj, k.meta)).copied());
    let mut effects = Vec::with_capacity(3);
    effects.push(place_effect(engine, state, obj, node, kind)?);
    if let Some(kind) = kind {
        effects.push(paint_effect(engine, state, obj, node, kind)?);
    }
    if engine.untrack(|| engine.inherits(obj, MultiEffect::static_meta())) {
        effects.push(glow_effect(engine, state, obj, node)?);
    }
    effects.push(children_effect(engine, state, kinds, obj, node)?);
    if let Some(shown) = state.borrow_mut().shown.get_mut(obj) {
        shown.effects = effects;
    }
    Ok(())
}

/// Stops showing `obj` and what is in it.
fn hide(engine: &Engine, state: &Rc<RefCell<State>>, obj: ObjectId) {
    let Some(shown) = state.borrow_mut().shown.remove(obj) else {
        return;
    };
    for effect in shown.effects {
        engine.stop_effect(effect);
    }
    for kid in shown.kids {
        // One that moved into another item already is that item's.
        let here = {
            let s = state.borrow();
            s.shown
                .get(kid)
                .and_then(|k| s.tree.node(k.node))
                .is_some_and(|n| n.parent() == Some(shown.node))
        };
        if here {
            hide(engine, state, kid);
        }
    }
    let budget = engine.extension::<PictureBudget>();
    budget.release(Owner::Effect(obj));
    engine.extension::<Layers>().let_go(obj, &budget);
    let mut s = state.borrow_mut();
    if let Some(mut glow) = s.glows.remove(&obj) {
        glow.leave_all(&budget);
    }
    // Taken again from a new copy if it is shown again.
    if let Some(copy) = s.layers.remove(&obj) {
        let _ = s.tree.remove(copy);
    }
    // Its children's nodes went with it above; what is left is its own.
    let _ = s.tree.remove(shown.node);
    s.changed = true;
}

/// Where `obj` is drawn: its place, size, opacity, visibility and clip.
fn place_effect(
    engine: &Engine,
    state: &Rc<RefCell<State>>,
    obj: ObjectId,
    node: NodeId,
    kind: Option<Kind>,
) -> Result<ljos_engine::NodeId, EngineError> {
    let state: Weak<RefCell<State>> = Rc::downgrade(state);
    engine.effect_in(obj, move |e| {
        let [x, y, z, w, h, opacity, rotation, scale, origin] = e
            .read_numbers(
                obj,
                [
                    Item::X.index,
                    Item::Y.index,
                    Item::Z.index,
                    Item::WIDTH.index,
                    Item::HEIGHT.index,
                    Item::OPACITY.index,
                    Item::ROTATION.index,
                    Item::SCALE.index,
                    Item::TRANSFORM_ORIGIN.index,
                ],
            )
            .unwrap_or_default();
        let [visible, clip] = e.read_values(obj, [Item::VISIBLE.index, Item::CLIP.index]);
        let size = Size::new(w.max(0.0), h.max(0.0));
        let clip = clip.to_boolean().then(|| {
            let mut spec = ClipSpec::bounds(size);
            if let Some(corners) = kind.and_then(|k| k.corners) {
                spec.radii = corners(e, obj, size);
            }
            spec
        });
        let local = transform(x, y, w, h, rotation, scale, origin as i32);
        let Some(state) = state.upgrade() else {
            return;
        };
        let mut s = state.borrow_mut();
        let t = &mut s.tree;
        t.set_local(node, local);
        t.set_size(node, size);
        t.set_z(node, z as f32);
        t.set_opacity(node, opacity.clamp(0.0, 1.0) as f32);
        t.set_visible(node, visible.to_boolean());
        t.set_clip(node, clip);
        s.changed = true;
    })
}

/// What `obj` paints, by its type's painter.
fn paint_effect(
    engine: &Engine,
    state: &Rc<RefCell<State>>,
    obj: ObjectId,
    node: NodeId,
    kind: Kind,
) -> Result<ljos_engine::NodeId, EngineError> {
    let state: Weak<RefCell<State>> = Rc::downgrade(state);
    engine.effect_in(obj, move |e| {
        let [w, h] = e
            .read_numbers(obj, [Item::WIDTH.index, Item::HEIGHT.index])
            .unwrap_or_default();
        let mut out = DisplayListBuilder::new();
        (kind.paint)(e, obj, Size::new(w.max(0.0), h.max(0.0)), &mut out);
        let content = (!out.is_empty()).then(|| out.finish_arc());
        let Some(state) = state.upgrade() else {
            return;
        };
        let mut s = state.borrow_mut();
        s.tree.set_content(node, content);
        s.changed = true;
    })
}

/// A picture to bring up to date.
#[derive(Clone, Copy)]
enum Make {
    /// The effect `obj`'s, made only when something draws it (`needed`).
    Glow {
        obj: ObjectId,
        needed: bool,
    },
    Layer(ObjectId),
}

/// Which pictures are drawn in which, told by walking the tree up from
/// where each is drawn. What is held is what the pictures are and where
/// they are, never which is in which: a picture may be in any number of
/// others, and memory for each such pair is memory no budget counts.
struct Nesting<'a> {
    tree: &'a RenderTree,
    /// The nodes the pictures are of, each with its picture: an effect's
    /// source and the mask it draws by, a layer's item. In the nodes' order.
    tops: Vec<(NodeId, usize)>,
    /// The nodes each picture is drawn by, in the pictures' order.
    places: Vec<(usize, NodeId)>,
}

/// How far a walk through those a picture is drawn in has come.
struct Up {
    picture: usize,
    /// In [`Nesting::places`], and the node reached from there.
    place: usize,
    node: Option<NodeId>,
    /// In [`Nesting::tops`], the next to look at for `node`.
    top: usize,
}

impl<'a> Nesting<'a> {
    fn new(
        tree: &'a RenderTree,
        mut tops: Vec<(NodeId, usize)>,
        mut places: Vec<(usize, NodeId)>,
    ) -> Self {
        tops.sort_unstable();
        // A Shape may fill two paths with one layer.
        places.sort_unstable();
        places.dedup();
        Self { tree, tops, places }
    }

    /// A walk through those `picture` is drawn in ([`Self::next`]).
    fn around(&self, picture: usize) -> Up {
        let mut up = Up {
            picture,
            place: self.places.partition_point(|(p, _)| *p < picture),
            node: None,
            top: 0,
        };
        let node = self.place(picture, up.place);
        self.at(&mut up, node);
        up
    }

    fn place(&self, picture: usize, place: usize) -> Option<NodeId> {
        let at = self.places.get(place).filter(|(p, _)| *p == picture);
        at.map(|(_, node)| *node)
    }

    fn at(&self, up: &mut Up, node: Option<NodeId>) {
        up.node = node;
        up.top = node.map_or(0, |n| self.tops.partition_point(|(top, _)| *top < n));
    }

    /// The next picture `up` is drawn in; one may come more than once. What
    /// is under a hidden or see-through node is not drawn with what is above
    /// that, as the source's own renderer leaves it out. That a picture's own
    /// node is hidden does not count: a hidden source is drawn by the effect
    /// that uses it. One in its own picture is left out of it, or in it as
    /// it was, and so is not told.
    fn next(&self, up: &mut Up) -> Option<usize> {
        loop {
            let node = up.node?;
            match self.tops.get(up.top) {
                Some(&(top, picture)) if top == node => {
                    up.top += 1;
                    if picture != up.picture {
                        return Some(picture);
                    }
                }
                _ => {
                    let n = self.tree.node(node).filter(|n| !n.is_unseen());
                    let mut to = n.and_then(|n| n.parent());
                    if to.is_none() {
                        up.place += 1;
                        to = self.place(up.picture, up.place);
                    }
                    self.at(up, to);
                }
            }
        }
    }

    /// The pictures up to `count`, each before those it is drawn in, and
    /// whether some draw each other in a ring, which is cut where it closes.
    fn order(&self, count: usize) -> (Vec<usize>, bool) {
        // 0: not yet seen, 1: those it is drawn in being placed, 2: placed.
        let mut mark = alloc::vec![0u8; count];
        let mut order = Vec::with_capacity(count);
        let mut ring = false;
        // Each once all it is drawn in are placed, so backwards. On the heap
        // and not the stack, which a device has little of.
        let mut path: Vec<Up> = Vec::new();
        for first in (0..count).rev() {
            if mark[first] != 0 {
                continue;
            }
            mark[first] = 1;
            path.push(self.around(first));
            while let Some(up) = path.last_mut() {
                match self.next(up) {
                    Some(i) if mark[i] == 0 => {
                        mark[i] = 1;
                        path.push(self.around(i));
                    }
                    Some(i) => ring |= mark[i] == 1,
                    None => {
                        mark[up.picture] = 2;
                        order.push(up.picture);
                        path.pop();
                    }
                }
            }
        }
        order.reverse();
        (order, ring)
    }

    /// Adds to `needed` each picture drawn in one that is.
    fn spread(&self, needed: &mut [bool], order: &[usize], ring: bool) {
        loop {
            let mut more = false;
            for &i in order.iter().rev() {
                if needed[i] {
                    continue;
                }
                let mut up = self.around(i);
                while let Some(around) = self.next(&mut up) {
                    if needed[around] {
                        needed[i] = true;
                        more = true;
                        break;
                    }
                }
            }
            // From the outermost in, once is enough, but for a ring.
            if !ring || !more {
                return;
            }
        }
    }
}

/// The effects and the `wanted` layers in the order their pictures are
/// brought up to date: what a picture has in it comes before it, an effect
/// where it is and a layer where the `Shape`s that sample it are (`drawn`:
/// a layer and such a Shape), though each may be hidden itself, as a hidden
/// source is drawn by the effect that uses it. A ring of pictures drawing
/// each other is cut where it closes, where the picture has the next one in
/// the ring as it was before. Whether there is such a ring.
fn make_order(
    tree: &RenderTree,
    shown: &SecondaryTable<ObjectId, Box<Shown>>,
    glows: &FxHashMap<ObjectId, Box<Glow>>,
    wanted: &[ObjectId],
    drawn: &[(ObjectId, ObjectId)],
) -> (Vec<Make>, bool) {
    let node = |o: ObjectId| shown.get(o).map(|s| s.node);
    let mut effects: Vec<ObjectId> = glows.keys().copied().collect();
    effects.sort_unstable();
    let count = effects.len() + wanted.len();
    let (mut tops, mut places) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut needed = Vec::with_capacity(count);
    for (i, obj) in effects.iter().enumerate() {
        let glow = &glows[obj];
        let of = [glow.params.source, glow.params.mask_source];
        tops.extend(of.into_iter().flatten().filter_map(node).map(|n| (n, i)));
        places.push((i, glow.node));
        needed.push(effect::shows(tree, glow.node));
    }
    for (i, item) in (effects.len()..).zip(wanted) {
        tops.extend(node(*item).map(|n| (n, i)));
        needed.push(true);
    }
    for (item, shape) in drawn {
        if let (Ok(i), Some(n)) = (wanted.binary_search(item), node(*shape)) {
            places.push((effects.len() + i, n));
        }
    }
    let nesting = Nesting::new(tree, tops, places);
    let (order, ring) = nesting.order(count);
    // An effect in a picture that is needed is in it, shown or not.
    nesting.spread(&mut needed, &order, ring);
    let make = |i: usize| match effects.get(i) {
        Some(&obj) => Make::Glow {
            obj,
            needed: needed[i],
        },
        None => Make::Layer(wanted[i - effects.len()]),
    };
    (order.into_iter().map(make).collect(), ring)
}

/// What `obj`, a `MultiEffect`, draws: its source over the source's
/// shadow, under a node of its own that is drawn before the items in it,
/// as an item's content is. The node stays last among its children, after
/// the items, whose places [`children_effect`] keeps.
fn glow_effect(
    engine: &Engine,
    state: &Rc<RefCell<State>>,
    obj: ObjectId,
    node: NodeId,
) -> Result<ljos_engine::NodeId, EngineError> {
    {
        let mut s = state.borrow_mut();
        let holder = s.tree.add_child(node);
        s.tree.set_z(holder, f32::MIN);
        s.glows.insert(obj, Box::new(Glow::new(node, holder)));
    }
    let state: Weak<RefCell<State>> = Rc::downgrade(state);
    engine.effect_in(obj, move |e| {
        let params = effect::params(e, obj);
        let Some(state) = state.upgrade() else {
            return;
        };
        let mut s = state.borrow_mut();
        if let Some(glow) = s.glows.get_mut(&obj) {
            glow.params = params;
        }
        s.changed = true;
    })
}

/// Which items are in `obj`, in the order they are drawn.
fn children_effect(
    engine: &Engine,
    state: &Rc<RefCell<State>>,
    kinds: &Rc<[Kind]>,
    obj: ObjectId,
    node: NodeId,
) -> Result<ljos_engine::NodeId, EngineError> {
    let weak: Weak<RefCell<State>> = Rc::downgrade(state);
    let kinds = kinds.clone();
    engine.effect_in(obj, move |e| {
        let kids: Vec<ObjectId> = match e.read(obj, Item::CHILDREN.index) {
            Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
            _ => Vec::new(),
        };
        let Some(state) = weak.upgrade() else {
            return;
        };
        // What it read is followed; what showing the items reads is
        // followed by their own effects.
        e.untrack(|| {
            let old = core::mem::take(
                &mut state
                    .borrow_mut()
                    .shown
                    .get_mut(obj)
                    .map(|s| core::mem::take(&mut s.kids))
                    .unwrap_or_default(),
            );
            // Gone from it and not moved into another item yet: hidden. One
            // moved into an item whose effect ran first is that item's now.
            for gone in old.iter().filter(|k| !kids.contains(k)) {
                let elsewhere = {
                    let s = state.borrow();
                    s.shown
                        .get(*gone)
                        .and_then(|g| s.tree.node(g.node))
                        .is_some_and(|n| n.parent() != Some(node))
                };
                if !elsewhere {
                    hide(e, &state, *gone);
                }
            }
            for (i, &kid) in kids.iter().enumerate() {
                let had = state.borrow().shown.get(kid).map(|k| k.node);
                match had {
                    Some(kid_node) => {
                        let mut s = state.borrow_mut();
                        let in_place = s.tree.node(node).and_then(|n| n.children().get(i).copied())
                            == Some(kid_node);
                        if !in_place {
                            let _ = s.tree.reparent(kid_node, node, Some(i));
                            s.changed = true;
                        }
                    }
                    None => {
                        if let Err(err) = attach(e, &state, &kinds, kid, node, i) {
                            e.log(
                                ljos_engine::LogLevel::Warning,
                                "ljos.bare.scene",
                                alloc::format!("an item is not shown: {err}"),
                            );
                        }
                    }
                }
            }
            if let Some(shown) = state.borrow_mut().shown.get_mut(obj) {
                shown.kids = kids;
            }
        });
    })
}

/// The map of an item at `(x, y)` to its parent, turned and scaled about
/// its `transformOrigin`, as the desktop does.
pub fn transform(x: f64, y: f64, w: f64, h: f64, rotation: f64, scale: f64, origin: i32) -> Affine {
    let t = Affine::translate((x, y));
    if rotation == 0.0 && scale == 1.0 {
        return t;
    }
    use transform_origin as o;
    let fx = match origin {
        o::TOP_LEFT | o::LEFT | o::BOTTOM_LEFT => 0.0,
        o::TOP_RIGHT | o::RIGHT | o::BOTTOM_RIGHT => 1.0,
        _ => 0.5,
    };
    let fy = match origin {
        o::TOP_LEFT | o::TOP | o::TOP_RIGHT => 0.0,
        o::BOTTOM_LEFT | o::BOTTOM | o::BOTTOM_RIGHT => 1.0,
        _ => 0.5,
    };
    let (ox, oy) = (fx * w, fy * h);
    t * Affine::translate((ox, oy))
        * Affine::rotate(rotation.to_radians())
        * Affine::scale(scale)
        * Affine::translate((-ox, -oy))
}
