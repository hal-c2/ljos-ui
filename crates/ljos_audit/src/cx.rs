//! What the checks share: the scene, the report they add to, and the
//! ways of naming and placing an item.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ljos_a11y::{NodeData, NodeKey, Role, role_word};
use ljos_engine::{Engine, LjosType, MetaRef, ObjectId};
use ljos_quick::{Accessible, AccessibleAttached, Item, QuickScene, Text};
use ljos_render::kurbo::{Point, Rect};
use ljos_render::{DrawOp, FrameSnapshot, NodeId};

use crate::Options;
use crate::finding::{Bounds, Finding};

/// A tree deeper than this is a cycle someone built by hand.
pub(crate) const DEPTH: usize = 4096;

#[cfg(test)]
thread_local! {
    /// Steps taken through the item tree, up or down: what a test counts
    /// to pin a check's cost to the scene's size without timing it.
    pub(crate) static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One step through the item tree.
#[inline]
pub(crate) fn step() {
    #[cfg(test)]
    STEPS.with(|s| s.set(s.get() + 1));
}

/// A node of the accessibility tree, with its parent.
pub(crate) type Node = (NodeKey, NodeKey, NodeData);

pub(crate) struct Cx<'a> {
    pub engine: &'a Engine,
    pub scene: &'a QuickScene,
    pub options: &'a Options,
    pub out: Vec<Finding>,
    nodes: OnceCell<Rc<Vec<Node>>>,
    /// How many nodes have each role and name, for locators.
    names: OnceCell<HashMap<(String, String), Vec<NodeKey>>>,
}

impl<'a> Cx<'a> {
    pub(crate) fn new(engine: &'a Engine, scene: &'a QuickScene, options: &'a Options) -> Self {
        Cx {
            engine,
            scene,
            options,
            out: Vec::new(),
            nodes: OnceCell::new(),
            names: OnceCell::new(),
        }
    }

    /// Adds a finding of `code` about `item`. The rule's code must be in
    /// `ljos_design::RULES`.
    pub(crate) fn report(
        &mut self,
        code: &'static str,
        item: Option<ObjectId>,
        message: String,
    ) -> &mut Finding {
        let rule = ljos_design::rule(code).unwrap_or_else(|| panic!("{code} is no rule"));
        let declared = item.and_then(|i| app_declared(self.engine, i));
        let used_at = declared
            .as_ref()
            .map(|(i, _)| used_at(self.engine, *i))
            .unwrap_or_default();
        let place = declared.map(|(_, place)| place);
        let data = item
            .and_then(|i| self.scene.accessible_node(i))
            .and_then(|k| self.scene.accessibility_tree().get(k).cloned());
        let (role, name) = match (&data, item) {
            (Some(d), _) => (
                Some(role_word(d.role).to_string()),
                d.name.trim().to_string(),
            ),
            // A Text that asks for no node is still read as a label of
            // what it says, and a report finds it by that.
            (None, Some(i)) if is_a::<Text>(self.engine, i) => {
                let text = self.engine.untrack(|| self.engine.read_native(i, "text"));
                (
                    Some("label".to_string()),
                    text.to_js_string().as_str().trim().to_string(),
                )
            }
            _ => (None, String::new()),
        };
        let name = Some(name).filter(|n| !n.is_empty());
        let locator = item.and_then(|i| self.locator(i, data.as_ref()));
        let bounds = item
            .and_then(|i| scene_rect(self.engine, i))
            .map(|r| Bounds {
                x: r.x0,
                y: r.y0,
                width: r.width(),
                height: r.height(),
            });
        self.out.push(Finding {
            code: rule.code,
            rule,
            item,
            place,
            used_at,
            role,
            name,
            locator,
            bounds,
            measured: None,
            message,
            points: Vec::new(),
        });
        self.out.last_mut().expect("just pushed")
    }

    /// The item behind a node.
    pub(crate) fn item(&self, key: NodeKey) -> Option<ObjectId> {
        self.scene.accessible_item(key)
    }

    /// The nodes that stand for an item, in tree order.
    pub(crate) fn nodes(&self) -> Rc<Vec<Node>> {
        Rc::clone(self.nodes.get_or_init(|| {
            let mut out = Vec::new();
            self.scene.accessibility_tree().walk(|key, parent, data| {
                if !key.is_announcement() {
                    out.push((key, parent, data.clone()));
                }
            });
            Rc::new(out)
        }))
    }

    /// A locator `app_find` finds the item by: its `objectName`, its
    /// role and name (and which of those it is), or its `id`.
    fn locator(&self, item: ObjectId, data: Option<&NodeData>) -> Option<String> {
        let e = self.engine;
        let object_name = e.untrack(|| e.read_native(item, "objectName").to_js_string());
        if !object_name.is_empty() {
            return Some(format!("#{}", object_name.as_str()));
        }
        let key = self.scene.accessible_node(item);
        if let (Some(data), Some(key)) = (data, key)
            && !data.name.trim().is_empty()
        {
            let role = role_word(data.role).to_string();
            let names = self.names.get_or_init(|| {
                let mut m: HashMap<(String, String), Vec<NodeKey>> = HashMap::new();
                for (k, _, d) in self.nodes().iter() {
                    m.entry((role_word(d.role).to_string(), d.name.clone()))
                        .or_default()
                        .push(*k);
                }
                m
            });
            let quoted = data.name.replace('\\', "\\\\").replace('"', "\\\"");
            let base = format!("role={role}[name=\"{quoted}\"]");
            let same = names.get(&(role, data.name.clone()));
            return Some(match same {
                Some(all) if all.len() > 1 => {
                    let nth = all.iter().position(|k| *k == key).unwrap_or(0);
                    format!("{base} >> nth={nth}")
                }
                _ => base,
            });
        }
        e.inspect_ids(&[item])
            .into_iter()
            .next()
            .flatten()
            .map(|id| format!("id={id}"))
    }
}

/// `file:line:column` of the QML that made the item.
pub(crate) fn place_of(engine: &Engine, item: ObjectId) -> Option<String> {
    let at = engine.declared_at(item)?;
    let at = at.trim_end().trim_end_matches(':');
    (!at.is_empty()).then(|| at.to_string())
}

/// Whether the application's own QML declared `obj` (not a style).
pub(crate) fn declared_by_app(engine: &Engine, obj: ObjectId) -> bool {
    place_of(engine, obj).is_some_and(|p| !ljos_controls::is_style_url(&p))
}

/// Where the application's own QML has the item: its place, or for what
/// a control's style makes (a button's label) or what has no place, the
/// nearest item above it the application declared. A finding is fixed
/// there, not in the style.
pub(crate) fn app_place(engine: &Engine, item: ObjectId) -> Option<String> {
    app_declared(engine, item).map(|(_, place)| place)
}

/// [`app_place`], with the item that is declared there.
fn app_declared(engine: &Engine, item: ObjectId) -> Option<(ObjectId, String)> {
    std::iter::once(item)
        .chain(ancestors(engine, item))
        .filter_map(|i| Some((i, place_of(engine, i)?)))
        .find(|(_, p)| !ljos_controls::is_style_url(p))
}

/// Where the components `obj` is declared inside are used, the nearest
/// first ([`Engine::used_at`]), a style's own left out.
pub(crate) fn used_at(engine: &Engine, obj: ObjectId) -> Vec<String> {
    engine
        .used_at(obj)
        .into_iter()
        .map(|p| format!("{}:{}:{}", p.file, p.line, p.column))
        .filter(|p| !ljos_controls::is_style_url(p))
        .collect()
}

/// Places `f` at `obj` rather than at the item it is about: a popup is
/// what the QML declares, and the item it is drawn as is made for it.
pub(crate) fn place_at(engine: &Engine, f: &mut Finding, obj: ObjectId) {
    if let Some(place) = place_of(engine, obj) {
        f.place = Some(place);
        f.used_at = used_at(engine, obj);
    }
}

/// Where an item is, for a message that points at it: its place, and
/// where the component it is part of is used. Two fields made by one
/// component are declared at the same line.
pub(crate) fn whereabouts(engine: &Engine, item: ObjectId) -> Option<String> {
    place_of(engine, item).map(|p| crate::finding::place_words(&p, &used_at(engine, item), ""))
}

/// A node as a message names it: `button "Save"`.
pub(crate) fn node_words(data: &NodeData) -> String {
    let role = role_word(data.role);
    if data.name.is_empty() {
        format!("the {role} with no name")
    } else {
        format!("the {role} {:?}", data.name)
    }
}

/// An item with no node as a message names it: by its `objectName` or
/// `id`, else by its type.
pub(crate) fn item_words(engine: &Engine, item: ObjectId) -> String {
    let ty = engine
        .meta_of(item)
        .map(|m| m.name.to_string())
        .unwrap_or_else(|| "item".into());
    let name = engine.read_native(item, "objectName").to_js_string();
    if name.is_empty() {
        format!("the {ty}")
    } else {
        format!("the {ty} {:?}", name.as_str())
    }
}

/// An item as a message names it: by its node when it has one.
pub(crate) fn words(cx: &Cx, item: ObjectId) -> String {
    let tree = cx.scene.accessibility_tree();
    match cx.scene.accessible_node(item).and_then(|k| tree.get(k)) {
        Some(data) => node_words(data),
        None => item_words(cx.engine, item),
    }
}

/// ` (file:line:column)`, or nothing.
pub(crate) fn at(engine: &Engine, item: ObjectId) -> String {
    whereabouts(engine, item)
        .map(|p| format!(" ({p})"))
        .unwrap_or_default()
}

/// Whether the node is something a user acts on. A text is focusable by
/// its role alone, as Qt has it, so that a screen reader can walk it: that
/// makes it nothing to press and nothing that wants a name.
pub(crate) fn acted_on(data: &NodeData) -> bool {
    data.actionable() && (data.qt_role != Role::StaticText || data.press)
}

pub(crate) fn has_name(data: &NodeData) -> bool {
    !data.name.trim().is_empty() || !data.labelled_by.is_empty()
}

pub(crate) fn is_a<T: LjosType>(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .meta_of(obj)
        .is_some_and(|m| m.inherits(T::static_meta()))
}

/// `Accessible.ignored`.
pub(crate) fn ignored(engine: &Engine, item: ObjectId) -> bool {
    engine
        .existing_attached_object(item, &MetaRef::Static(Accessible::static_meta()))
        .is_some_and(|att| {
            engine
                .read(att, AccessibleAttached::IGNORED.index)
                .to_boolean()
        })
}

/// Every item the scene shows, popups and all, parents first; not the
/// rows a view keeps and does not show.
pub(crate) fn shown_items(cx: &Cx) -> Vec<ObjectId> {
    let tree = cx.scene.render_tree();
    let mut out = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(id) = stack.pop() {
        step();
        let Some(node) = tree.node(id) else { continue };
        if !node.visible() {
            continue;
        }
        if let Some(item) = cx.scene.item_of(id).filter(|i| cx.engine.is_alive(*i)) {
            // A row its view does not show is not laid out either: what
            // it holds would be measured as it was, or never was.
            if cx.scene.is_culled(item) {
                continue;
            }
            out.push(item);
        }
        stack.extend(node.children().iter().rev().copied());
    }
    out
}

/// The items [`shown_items`] lists that are `outer` or [`within`] it,
/// found from `outer`'s own items rather than by a walk of the whole
/// tree: a check that asks it of every button of a long list asks each
/// only of that button's parts. In no particular order.
pub(crate) fn shown_inside(cx: &Cx, outer: ObjectId) -> Vec<ObjectId> {
    let tree = cx.scene.render_tree();
    let root = tree.root();
    // Whether the walk down from the root reaches a node: it and every
    // node above it are visible, and none is the item of a culled row.
    // Each node is decided once, so the items of one row share the walk
    // up to it.
    let mut reached: HashMap<NodeId, bool> = HashMap::new();
    let mut reaches = |start: NodeId| -> bool {
        let mut path = Vec::new();
        let mut cur = Some(start);
        let mut answer = false;
        while let Some(id) = cur {
            if let Some(&known) = reached.get(&id) {
                answer = known;
                break;
            }
            step();
            path.push(id);
            let Some(node) = tree.node(id) else { break };
            let culled = cx
                .scene
                .item_of(id)
                .filter(|i| cx.engine.is_alive(*i))
                .is_some_and(|i| cx.scene.is_culled(i));
            if !node.visible() || culled || path.len() > DEPTH {
                break;
            }
            if id == root {
                answer = true;
                break;
            }
            cur = node.parent();
        }
        // A node the walk stopped at hides those below it; one it passed
        // through is reached exactly when the node above it is.
        for id in path {
            reached.insert(id, answer);
        }
        answer
    };
    inside(cx.engine, outer)
        .into_iter()
        .filter(|i| cx.engine.is_alive(*i))
        .filter(|i| {
            cx.scene
                .node_of(*i)
                .is_some_and(|n| cx.scene.item_of(n) == Some(*i) && reaches(n))
        })
        .collect()
}

/// Whether the item is shown and enabled, as focus asks.
pub(crate) fn takes_focus(engine: &Engine, item: ObjectId) -> bool {
    engine.read(item, Item::VISIBLE.index).to_boolean()
        && engine.read(item, Item::ENABLED.index).to_boolean()
}

/// The items above `item`, nearest first.
pub(crate) fn ancestors(engine: &Engine, item: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
    let mut cur = engine.visual_parent(item);
    let mut depth = 0;
    std::iter::from_fn(move || {
        let here = cur.filter(|_| depth < DEPTH)?;
        step();
        depth += 1;
        cur = engine.visual_parent(here);
        Some(here)
    })
}

/// Whether `inner` is `outer` or lies inside it.
pub(crate) fn within(engine: &Engine, inner: ObjectId, outer: ObjectId) -> bool {
    inner == outer || ancestors(engine, inner).any(|a| a == outer)
}

/// `outer` and every item inside it: the items [`within`] it, found by
/// one walk down rather than a walk up from each item asked about.
pub(crate) fn inside(engine: &Engine, outer: ObjectId) -> HashSet<ObjectId> {
    let mut out = HashSet::from([outer]);
    let mut level = vec![outer];
    // As deep as `within` walks up, and no deeper.
    for _ in 0..DEPTH {
        if level.is_empty() {
            break;
        }
        level = level
            .iter()
            .flat_map(|i| engine.visual_children(*i))
            .filter(|c| {
                step();
                out.insert(*c)
            })
            .collect();
    }
    out
}

/// Whether `inner` is `outer` or belongs to it, as the author wrote it: a
/// popup belongs to the item it was given as its parent, though it draws
/// in the window's overlay and so is not [`within`] it.
pub(crate) fn belongs_to(engine: &Engine, inner: ObjectId, outer: ObjectId) -> bool {
    let mut cur = Some(inner);
    for _ in 0..DEPTH {
        let Some(here) = cur else {
            return false;
        };
        if here == outer {
            return true;
        }
        cur = match ljos_controls::item_popup(engine, here) {
            Some(popup) => engine
                .untrack(|| engine.read_native(popup, "parent"))
                .as_object(),
            None => engine.visual_parent(here),
        };
    }
    false
}

/// The item's box in the scene's coordinates: the bounds of its four
/// corners, so a turned item has the box around it.
pub(crate) fn scene_rect(engine: &Engine, item: ObjectId) -> Option<Rect> {
    if !engine.is_alive(item) || !ljos_quick::is_item(engine, item) {
        return None;
    }
    let (w, h) = engine.untrack(|| {
        (
            engine.read(item, Item::WIDTH.index).to_number(),
            engine.read(item, Item::HEIGHT.index).to_number(),
        )
    });
    if !(w.is_finite() && h.is_finite()) {
        return None;
    }
    Some(scene_box(engine, item, Rect::new(0.0, 0.0, w, h)))
}

/// The box in the scene around a rect in an item's own coordinates, as
/// the item and everything it is in are drawn: moved, scaled, rotated.
/// Lengths an item reads off itself (its padding, how far it scrolls,
/// what its text needs) are in its own coordinates, and only mean scene
/// pixels once mapped here.
pub(crate) fn scene_box(engine: &Engine, item: ObjectId, local: Rect) -> Rect {
    let corners = [
        (local.x0, local.y0),
        (local.x1, local.y0),
        (local.x0, local.y1),
        (local.x1, local.y1),
    ]
    .map(|(x, y)| ljos_quick::map_to_scene(engine, item, Point::new(x, y)));
    corners[1..]
        .iter()
        .fold(Rect::from_points(corners[0], corners[0]), |r, c| {
            r.union_pt(*c)
        })
}

/// Whether nothing of the item is on screen: it lies wholly outside the
/// window or the clip of something above it (a page of a swipe view that
/// is not the current one). Ljós does not describe such an item to an
/// assistive technology until it is shown.
pub(crate) fn clipped_away(cx: &Cx, item: ObjectId) -> bool {
    let e = cx.engine;
    let Some(r) = scene_rect(e, item) else {
        return false;
    };
    let apart = |o: Rect| r.x1 <= o.x0 || r.x0 >= o.x1 || r.y1 <= o.y0 || r.y0 >= o.y1;
    if r.area() > 0.0 && apart(cx.scene.viewport()) {
        return true;
    }
    ancestors(e, item)
        .filter(|a| e.untrack(|| e.read(*a, Item::CLIP.index)).to_boolean())
        .filter_map(|a| scene_rect(e, a))
        .any(|o| r.area() > 0.0 && apart(o))
}

/// The opacity the item is shown with: its own times its ancestors'.
pub(crate) fn shown_opacity(engine: &Engine, item: ObjectId) -> f64 {
    let own = |i: ObjectId| {
        engine
            .untrack(|| engine.read(i, Item::OPACITY.index))
            .to_number()
    };
    std::iter::once(item)
        .chain(ancestors(engine, item))
        .filter(|i| ljos_quick::is_item(engine, *i))
        .map(own)
        .product()
}

/// A length without a tail of zeros.
pub(crate) fn trim(n: f64) -> String {
    let s = format!("{n:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// Whether `obj` scrolls what it holds: a Flickable or a ScrollView.
pub(crate) fn is_scroller(engine: &Engine, obj: ObjectId) -> bool {
    is_a::<ljos_quick::Flickable>(engine, obj) || is_a::<ljos_controls::ScrollView>(engine, obj)
}

/// A property of `obj` as a number, read without tracking it.
pub(crate) fn number(engine: &Engine, obj: ObjectId, name: &str) -> f64 {
    engine.untrack(|| engine.read_native(obj, name)).to_number()
}

/// What the type of `obj` calls the member a native type calls `native`:
/// advice names the property as the application is written, so a Text in
/// Ljós's own module is told about `format`, one in Qt's `textFormat`.
pub(crate) fn own_name(engine: &Engine, obj: ObjectId, native: &str) -> String {
    engine
        .find_native_property(obj, native)
        .and_then(|p| Some(engine.meta_of(obj)?.property(p)?.name.to_string()))
        .unwrap_or_else(|| native.to_string())
}

/// The slack of `ljos_design::limits::audit::SLACK_PX`.
pub(crate) fn slack() -> f64 {
    f64::from(ljos_design::limits::audit::SLACK_PX)
}

/// How far `inner` reaches past `outer` on each side (left, top, right,
/// bottom); 0 where it does not.
pub(crate) fn overhang(inner: Rect, outer: Rect) -> [f64; 4] {
    [
        (outer.x0 - inner.x0).max(0.0),
        (outer.y0 - inner.y0).max(0.0),
        (inner.x1 - outer.x1).max(0.0),
        (inner.y1 - outer.y1).max(0.0),
    ]
}

/// The sides of [`overhang`] past the slack, in words: `"the right edge
/// by 40 px"`.
pub(crate) fn overhang_words(over: [f64; 4]) -> Option<String> {
    let names = ["left", "top", "right", "bottom"];
    let parts: Vec<String> = over
        .iter()
        .zip(names)
        .filter(|(n, _)| **n > slack())
        .map(|(n, side)| format!("the {side} edge by {} px", trim(*n)))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" and "))
}

/// Whether anything under `part` is painted in a colour that can be seen.
pub(crate) fn paints(cx: &Cx, snapshot: &FrameSnapshot, part: ObjectId) -> bool {
    snapshot.items.iter().any(|p| {
        p.opacity > 0.0
            && cx
                .scene
                .item_of(p.node)
                .is_some_and(|i| within(cx.engine, i, part))
            && p.list.as_ref().is_some_and(|l| {
                l.ops().iter().any(|op| match op {
                    DrawOp::Rect { fill, border, .. } => {
                        !fill.is_invisible()
                            || border
                                .as_ref()
                                .is_some_and(|b| b.width > 0.0 && !b.paint.is_invisible())
                    }
                    DrawOp::Glyphs { .. }
                    | DrawOp::Text { .. }
                    | DrawOp::Path { .. }
                    | DrawOp::Shape { .. }
                    | DrawOp::Image { .. }
                    | DrawOp::NinePatch { .. } => true,
                    _ => false,
                })
            })
    })
}
