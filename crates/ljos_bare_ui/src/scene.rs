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
    /// next frame, in the order every frame takes, effects first since a
    /// layer's picture has their pictures in it: each effect's pictures are
    /// made again from what its source paints now, and then the layers'
    /// pictures that were refused are taken again. So the pictures kept
    /// come first, then the effects', then the layers' taken anew. What the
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
    /// go, which this one replaces, is asked for again once, and the frame
    /// composed again with it: what it did not fit beside is freed by then.
    pub fn frame_with<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) -> Vec<PixelRect> {
        if let Some(engine) = self.engine.upgrade() {
            // Only what this frame frees asks again.
            engine.extension::<PictureBudget>().take_freed();
        }
        let mut damage = self.pass(renderer);
        if self.ask_again() {
            damage.extend(self.pass(renderer));
        }
        damage
    }

    /// Lets each picture refused ask again when composing the frame freed
    /// what the frame before held. Whether any does.
    fn ask_again(&self) -> bool {
        let Some(engine) = self.engine.upgrade() else {
            return false;
        };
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
        // The glows first, so a layer's picture has those in it as this
        // frame draws them; then again, for what paints again with a new
        // picture.
        self.update_glows(renderer);
        // A layer with another's picture in it is taken again once that
        // picture is in it: a round for each layer nested in another, and
        // no more rounds than layers, for a ring of layers sampling each
        // other.
        let mut rounds = self
            .engine
            .upgrade()
            .map_or(0, |e| e.extension::<Layers>().wanted().len());
        while self.take_layers(renderer) && rounds > 1 {
            rounds -= 1;
        }
        self.update_glows(renderer);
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

    /// Brings each glow's shadow up to date with what it draws, those a
    /// glow draws first.
    fn update_glows<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) {
        let Some(engine) = self.engine.upgrade() else {
            return;
        };
        let sampled: Vec<ObjectId> = engine
            .extension::<Layers>()
            .wanted()
            .into_iter()
            .filter(|item| layer::enabled(&engine, *item))
            .collect();
        let budget = engine.extension::<PictureBudget>();
        let mut s = self.state.borrow_mut();
        if !s.changed || s.glows.is_empty() {
            return;
        }
        let State {
            tree,
            shown,
            glows,
            masks,
            ..
        } = &mut *s;
        let sampled: Vec<NodeId> = sampled
            .iter()
            .filter_map(|item| shown.get(*item))
            .map(|s| s.node)
            .collect();
        for (obj, needed) in glow_order(tree, shown, glows, &sampled) {
            let Some(glow) = glows.get_mut(&obj) else {
                continue;
            };
            let node = |o: Option<ObjectId>| o.and_then(|o| shown.get(o)).map(|s| s.node);
            let (source, mask) = (node(glow.params.source), node(glow.params.mask_source));
            glow.update(&engine, obj, tree, source, mask, masks, renderer, needed);
            budget.settle(Owner::Effect(obj), glow.bytes(), glow.is_refused());
            budget.settle(Owner::Work, masks.work_bytes(), false);
        }
    }

    /// Takes the pictures of the layers something samples whose items
    /// paint differently since they were last taken, and tells what
    /// samples them, which paints again before the frame is composed.
    /// One the budget does not hold is refused, and what samples it fills
    /// with its colour. True when it took one.
    fn take_layers<G: GlyphMasks>(&self, renderer: &mut TileRenderer<G>) -> bool {
        let Some(engine) = self.engine.upgrade() else {
            return false;
        };
        let layers = engine.extension::<Layers>();
        let budget = engine.extension::<PictureBudget>();
        let wanted = layers.wanted();
        let mut taken = Vec::new();
        {
            let mut s = self.state.borrow_mut();
            if !s.changed || (wanted.is_empty() && s.layers.is_empty()) {
                return false;
            }
            let State {
                tree,
                shown,
                masks,
                layers: copies,
                ..
            } = &mut *s;
            copies.retain(|item, copy| {
                let keep = wanted.binary_search(item).is_ok();
                if !keep {
                    let _ = tree.remove(*copy);
                    budget.release(Owner::Layer(*item));
                }
                keep
            });
            for item in wanted {
                if !layer::enabled(&engine, item) {
                    layers.forget(item, &budget);
                    if let Some(copy) = copies.remove(&item) {
                        let _ = tree.remove(copy);
                    }
                    continue;
                }
                // Not live: the first picture stays, whatever the item
                // paints since.
                if layers.has(item) && !layer::live(&engine, item) {
                    continue;
                }
                let Some(node) = shown.get(item).map(|s| s.node) else {
                    continue;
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
                if effect::copy_root(tree, node, copy, copy, size)
                    || fresh
                    || layers.is_wanted(item)
                {
                    // The picture before is drawn over when nothing else
                    // holds it, and counted while a reader or the last
                    // frame still draws it.
                    let reuse = layers.retake(item, &budget);
                    let mut room = Room::new(&engine, Owner::Layer(item), "layer");
                    let image = masks.layer_picture(tree, renderer, node, reuse, &mut room);
                    let bytes = image.as_ref().map_or(0, ImageHandle::byte_len);
                    budget.settle(Owner::Layer(item), bytes, room.is_refused());
                    budget.settle(Owner::Work, masks.work_bytes(), false);
                    if room.is_refused() {
                        layers.refuse(item);
                    } else {
                        layers.put(item, image);
                    }
                    taken.push(item);
                }
            }
        }
        // Out of the borrow: what samples a picture paints again at once.
        let took = !taken.is_empty();
        for item in taken {
            let _ = engine.notify(item, LayerProps::get().enabled);
        }
        took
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

/// The effects in the order their shadows are brought up to date, each
/// with whether anything draws it. An effect another one draws, as its
/// source or inside it, comes before it, and is brought up to date though
/// hidden itself, as a hidden source is drawn by the effect that uses it.
/// A ring of effects drawing each other is cut where it closes: the effect
/// there draws what the next one in the ring drew the frame before.
fn glow_order(
    tree: &RenderTree,
    shown: &SecondaryTable<ObjectId, Box<Shown>>,
    glows: &FxHashMap<ObjectId, Box<Glow>>,
    sampled: &[NodeId],
) -> Vec<(ObjectId, bool)> {
    let mut ids: Vec<ObjectId> = glows.keys().copied().collect();
    ids.sort_unstable();
    let node = |i: usize| glows[&ids[i]].node;
    // feeds[i]: the effects that effect i draws.
    let feeds: Vec<Vec<usize>> = (0..ids.len())
        .map(|i| {
            // What it draws: its source, and the mask it draws by.
            let params = &glows[&ids[i]].params;
            let tops: Vec<NodeId> = [params.source, params.mask_source]
                .into_iter()
                .filter_map(|o| o.and_then(|o| shown.get(o)).map(|s| s.node))
                .collect();
            (0..ids.len())
                .filter(|&j| j != i && tops.iter().any(|&t| drawn_within(tree, node(j), t)))
                .collect()
        })
        .collect();
    // 0: not yet seen, 1: being ordered, 2: placed.
    let mut mark = alloc::vec![0u8; ids.len()];
    let mut order = Vec::with_capacity(ids.len());
    for i in 0..ids.len() {
        place(i, &feeds, &mut mark, &mut order);
    }
    // A glow in a layer something samples is in its picture, shown or not.
    let mut needed: Vec<bool> = (0..ids.len())
        .map(|i| {
            effect::shows(tree, node(i)) || sampled.iter().any(|&l| drawn_within(tree, node(i), l))
        })
        .collect();
    // Those that draw others are last in `order`: whether each is needed
    // is known before what it draws is.
    for &i in order.iter().rev() {
        if needed[i] {
            for &j in &feeds[i] {
                needed[j] = true;
            }
        }
    }
    order.into_iter().map(|i| (ids[i], needed[i])).collect()
}

/// Puts effect `i` in `order` after the effects it draws.
fn place(i: usize, feeds: &[Vec<usize>], mark: &mut [u8], order: &mut Vec<usize>) {
    if mark[i] != 0 {
        return;
    }
    mark[i] = 1;
    for &j in &feeds[i] {
        place(j, feeds, mark, order);
    }
    mark[i] = 2;
    order.push(i);
}

/// Whether `node` is `top`, or under it and drawn with it: what is under
/// a hidden or see-through node below `top` is not, as the source's own
/// renderer leaves it out. `top`'s own visibility does not count: a hidden
/// source is drawn by the effect that uses it.
fn drawn_within(tree: &RenderTree, mut node: NodeId, top: NodeId) -> bool {
    loop {
        if node == top {
            return true;
        }
        let Some(n) = tree.node(node) else {
            return false;
        };
        if n.is_unseen() {
            return false;
        }
        match n.parent() {
            Some(p) => node = p,
            None => return false,
        }
    }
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
