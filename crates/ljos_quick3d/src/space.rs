//! Where a node is in the scene, and the mappings between spaces: a
//! node's own, the scene's, and a camera's viewport.
//!
//! A node's parent is its `parent`: the object it is declared in (a
//! `Repeater3D`'s nodes are its children) until it is set to another,
//! which moves the node into that one's `data`, where the scene is walked.
//! The transforms are read, and so tracked, all the way up: a binding on
//! `scenePosition` follows every parent's move and every reparenting.

use ljos::item::ljos_3d::math::{Mat4, Quat, Vec3};
use ljos::item::ljos_3d::pick::Viewport;
use ljos::item::ljos_3d::scene::Transform;
use ljos::prelude::*;

use ljos::item::Item;
use ljos::ljos_engine::WriteKind;

use crate::node::{Held, IDENTITY, host_write, quat, vec3};
use crate::{Camera, Node, Object3D, View3D};

/// A node's transform in scene space.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub world: Mat4,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Place {
    pub(crate) const SCENE: Place = Place {
        world: Mat4::IDENTITY,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
}

/// `obj`'s parent node, if its parent is one. Tracked.
pub fn parent_node(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    parent(e, obj).filter(|p| e.is::<Node>(*p))
}

/// Whether `node` is `scene` or in it: `scene` above it, or a view whose
/// `scene` it is. Not tracked: asked while sweeping for new nodes.
pub fn in_scene(e: &Engine, node: ObjectId, scene: ObjectId) -> bool {
    e.untrack(|| {
        let mut at = Some(node);
        while let Some(o) = at {
            if o == scene
                || (e.is::<View3D>(o) && e.get(o, View3D::SCENE).ok().flatten() == Some(scene))
            {
                return true;
            }
            at = parent(e, o);
        }
        false
    })
}

/// What `node` is in, nearest first, as far up as [`in_scene`] looks.
/// Tracked: an effect that reads it runs again when `node`, or anything it
/// is in, moves, which is how something kept for a scene learns it left.
pub fn ancestors(e: &Engine, node: ObjectId) -> Vec<ObjectId> {
    let mut found = Vec::new();
    let mut at = parent(e, node);
    while let Some(o) = at {
        found.push(o);
        at = parent(e, o);
    }
    found
}

/// What `obj` is in: what holds it once it completed or was put in a
/// `data`, its owner before and for what is not a 3D object. Tracked: a
/// move writes `parent`.
fn parent(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    let held = e.with(obj, |o: &Object3D| o.held);
    if held.is_ok() {
        // Read before it completes too: what is asked then (a body that
        // completed before the node it is in) learns of the node being
        // held, and of every move after, through `parent`'s writes.
        e.read(obj, Object3D::PARENT.index);
    }
    match held {
        Ok(Some(held)) => held.by,
        _ => e.owner(obj),
    }
}

/// What `parent` says of the holder `at`. A view holds its scene's top
/// nodes, but is no `Object3D`: their `parent` is empty, as Qt's names a
/// scene root no QML declares.
fn as_parent(e: &Engine, at: Option<ObjectId>) -> Option<ObjectId> {
    at.filter(|p| e.is::<Object3D>(*p))
}

/// `obj` completed: what it was declared in, or the parent it was given,
/// holds it from now on.
pub(crate) fn hold(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    // What it was put in rather than what made it: content declared in a
    // component may go to the `data` of a node inside that.
    let by = match e.with(obj, |o: &Object3D| o.held)? {
        Some(held) => held.by,
        None => e.owner(obj),
    };
    let given = e
        .untrack(|| e.read(obj, Object3D::PARENT.index))
        .as_object();
    e.with_mut(obj, |o: &mut Object3D| {
        o.held = Some(Held {
            by,
            completed: true,
        });
    })?;
    match given {
        Some(p) if Some(p) != by => {
            move_or_stay(e, obj, Some(p), as_parent(e, by));
            Ok(())
        }
        Some(_) => Ok(()),
        None => {
            let p = as_parent(e, by);
            if p.is_some() {
                e.write(obj, Object3D::PARENT.index, object(p), WriteKind::Host)?;
            }
            Ok(())
        }
    }
}

/// [`Object3D::parent`] written: a completed object moves to its new
/// parent.
pub(crate) fn parent_written(cx: &Cx<'_>, _: PropIndex) {
    let (e, obj) = (cx.engine, cx.this);
    let Ok(Some(Held {
        by: at,
        completed: true,
    })) = e.with(obj, |o: &Object3D| o.held)
    else {
        return;
    };
    // Read, so a bound `parent` is brought up to date and its next change
    // is told too.
    let p = e.read(obj, Object3D::PARENT.index).as_object();
    let now = as_parent(e, at);
    if p == now {
        return;
    }
    move_or_stay(e, obj, p, now);
}

/// Moves `obj` to `to`, or warns and has its `parent` say what still holds
/// it.
fn move_or_stay(e: &Engine, obj: ObjectId, to: Option<ObjectId>, now: Option<ObjectId>) {
    if let Err(err) = move_to(e, obj, to) {
        e.warn(format!("QtQuick3D Object3D: cannot set parent: {err}"));
        let _ = e.write(obj, Object3D::PARENT.index, object(now), WriteKind::Host);
    }
}

/// `obj` was put in the `data` of `to`, which holds it from now on.
pub(crate) fn put(e: &Engine, obj: ObjectId, to: ObjectId) -> Result<(), EngineError> {
    let held = e.with(obj, |o: &Object3D| o.held)?;
    match held {
        Some(Held {
            by,
            completed: true,
        }) if by != Some(to) => move_to(e, obj, Some(to)),
        Some(Held { by: Some(by), .. }) if by == to => {
            if !in_data(e, to, obj) {
                e.list_push(to, Object3D::DATA.index, obj)?;
            }
            Ok(())
        }
        // Not completed yet: `parent` may be declared, and is looked at
        // when it does.
        _ => {
            let by = held.map_or_else(|| e.owner(obj), |h| h.by);
            // What was made for `to` and is in nothing yet is not above it.
            if by != Some(to) {
                check_outside(e, obj, to)?;
            }
            e.batch(|| {
                if by != Some(to) {
                    take_out(e, obj, by)?;
                }
                e.with_mut(obj, |o: &mut Object3D| {
                    o.held = Some(Held {
                        by: Some(to),
                        completed: false,
                    });
                })?;
                e.list_push(to, Object3D::DATA.index, obj)?;
                Ok(())
            })
        }
    }
}

/// `obj` was taken out of the `data` of `from`: it has no parent then.
pub(crate) fn taken_from(e: &Engine, obj: ObjectId, from: ObjectId) -> Result<(), EngineError> {
    match e.with(obj, |o: &Object3D| o.held)? {
        Some(held) if held.by == Some(from) && held.completed => move_to(e, obj, None),
        held => {
            if held.is_some_and(|h| h.by == Some(from)) {
                e.with_mut(obj, |o: &mut Object3D| {
                    o.held = Some(Held {
                        by: None,
                        completed: false,
                    });
                })?;
            }
            e.list_remove(from, Object3D::DATA.index, obj).map(drop)
        }
    }
}

/// Whether `node`'s `data` has `obj`, looked for from its end.
fn in_data(e: &Engine, node: ObjectId, obj: ObjectId) -> bool {
    match e.untrack(|| e.read(node, Object3D::DATA.index)) {
        Value::List(l) => l.iter().rev().any(|v| v.as_object() == Some(obj)),
        _ => false,
    }
}

/// Refuses a `to` that is `obj` or in what it holds, which would make a
/// ring of the scene.
fn check_outside(e: &Engine, obj: ObjectId, to: ObjectId) -> Result<(), EngineError> {
    let mut at = Some(to);
    while let Some(p) = at {
        if p == obj {
            return Err(EngineError::InsideItself);
        }
        at = e.untrack(|| parent(e, p));
    }
    Ok(())
}

/// Takes `obj` out of the lists of what held it.
fn take_out(e: &Engine, obj: ObjectId, from: Option<ObjectId>) -> Result<(), EngineError> {
    if let Some(f) = from.filter(|f| e.is_alive(*f)) {
        for list in data_lists(e, f) {
            // Wherever it is: a copy left behind would list it in two nodes.
            e.list_remove_all(f, list, obj)?;
        }
    }
    Ok(())
}

/// Moves `obj` from the `data` of what holds it to the end of `to`'s.
fn move_to(e: &Engine, obj: ObjectId, to: Option<ObjectId>) -> Result<(), EngineError> {
    if let Some(t) = to {
        check_outside(e, obj, t)?;
    }
    let Some(held) = e.with(obj, |o: &Object3D| o.held)? else {
        return Ok(());
    };
    e.batch(|| {
        take_out(e, obj, held.by)?;
        if let Some(t) = to {
            for list in data_lists(e, t) {
                e.list_push(t, list, obj)?;
            }
        }
        // Before `parent` is written, so its hook finds nothing to move.
        e.with_mut(obj, |o: &mut Object3D| {
            o.held = Some(Held {
                by: to,
                completed: true,
            });
        })?;
        e.write(obj, Object3D::PARENT.index, object(to), WriteKind::Host)?;
        Ok(())
    })
}

fn object(o: Option<ObjectId>) -> Value {
    o.map_or(Value::Null, Value::Object)
}

/// The lists of `holder` a scene object it holds is in: a 3D object's
/// `data`, or an item's `data` and `resources` (a view's nodes are its
/// resources).
fn data_lists(e: &Engine, holder: ObjectId) -> Vec<PropIndex> {
    if e.is::<Object3D>(holder) {
        vec![Object3D::DATA.index]
    } else if e.is::<Item>(holder) {
        vec![Item::DATA.index, Item::RESOURCES.index]
    } else {
        Vec::new()
    }
}

/// `obj`'s place in the scene; the scene's own for an object that is not
/// a node. Tracked.
pub fn place(e: &Engine, obj: ObjectId) -> Place {
    if !e.is::<Node>(obj) {
        return Place::SCENE;
    }
    let parent = parent_node(e, obj).map_or(Place::SCENE, |p| place(e, p));
    let position = vec3(e.get(obj, Node::POSITION).unwrap_or_default());
    let rotation = quat(e.get(obj, Node::ROTATION).unwrap_or(IDENTITY));
    let scale = vec3(e.get(obj, Node::SCALE).unwrap_or(ONE));
    let pivot = vec3(e.get(obj, Node::PIVOT).unwrap_or_default());
    let own = Transform::about_pivot(position, rotation, scale, pivot);
    Place {
        world: parent.world * own.matrix(),
        rotation: parent.rotation * rotation,
        scale: Vec3::new(
            parent.scale.x * scale.x,
            parent.scale.y * scale.y,
            parent.scale.z * scale.z,
        ),
    }
}

const ONE: Vector3d = Vector3d {
    x: 1.0,
    y: 1.0,
    z: 1.0,
};

pub(crate) fn to_value(v: Vec3) -> Value {
    Value::Vector3d(Vector3d {
        x: v.x,
        y: v.y,
        z: v.z,
    })
}

/// A `vector3d` argument; anything else is the origin.
pub(crate) fn from_value(v: &Value) -> Vec3 {
    match v {
        Value::Vector3d(v) => vec3(*v),
        _ => Vec3::ZERO,
    }
}

fn quaternion(q: Quat) -> Quaternion {
    Quaternion {
        scalar: q.w,
        x: q.x,
        y: q.y,
        z: q.z,
    }
}

/// The scene-space properties, and how each is read off a [`Place`].
const SCENE_PROPS: [PropIndex; 6] = [
    Node::SCENE_POSITION.index,
    Node::SCENE_ROTATION.index,
    Node::SCENE_SCALE.index,
    Node::FORWARD.index,
    Node::UP.index,
    Node::RIGHT.index,
];

const SCENE_PARTS: [fn(&Place) -> Value; 6] = [
    |p| to_value(p.world.translation()),
    |p| Value::Quaternion(std::sync::Arc::new(quaternion(p.rotation))),
    |p| to_value(p.scale),
    |p| to_value(p.rotation.rotate(Vec3::new(0.0, 0.0, -1.0))),
    |p| to_value(p.rotation.rotate(Vec3::new(0.0, 1.0, 0.0))),
    |p| to_value(p.rotation.rotate(Vec3::new(1.0, 0.0, 0.0))),
];

/// Binds the scene-space properties of the node `obj` when each is first
/// read: most nodes are never asked where they are.
fn bind_scene_properties(e: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    // First, as a handler of the others may read it: one that observes them
    // is run from here as soon as it is told their values.
    e.bind_on_read(obj, Node::SCENE_TRANSFORM.index, |e, obj, prop| {
        e.bind_initial(obj, prop, move |e| scene_transform(e, &place(e, obj)))
    })?;
    for prop in SCENE_PROPS {
        e.bind_on_read(obj, prop, |e, obj, prop| {
            let i = SCENE_PROPS.iter().position(|p| *p == prop).unwrap_or(0);
            let make = SCENE_PARTS[i];
            e.bind_initial(obj, prop, move |e| make(&place(e, obj)))
        })?;
    }
    Ok(())
}

/// `place` as a `matrix4x4`, row by row; [`Mat4`] is by columns.
fn scene_transform(e: &Engine, place: &Place) -> Value {
    let mut rows = [0.0; 16];
    for (c, column) in place.world.0.iter().enumerate() {
        for (r, x) in column.iter().enumerate() {
            rows[r * 4 + c] = f64::from(*x);
        }
    }
    ljos::item::matrix_value(e, rows)
}

fn inverse(m: Mat4) -> Mat4 {
    m.inverse().unwrap_or(Mat4::IDENTITY)
}

#[ljos_impl]
impl Node {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        hold(cx.engine, cx.this)?;
        ljos::item::attach_stateless(cx.engine, cx.this);
        bind_scene_properties(cx.engine, cx.this)
    }

    #[ljos(invokable, name = "mapPositionToScene")]
    fn map_position_to_scene(cx: &Cx, local: Value) -> Value {
        let world = place(cx.engine, cx.this).world;
        to_value(world.transform_point(from_value(&local)))
    }

    #[ljos(invokable, name = "mapPositionFromScene")]
    fn map_position_from_scene(cx: &Cx, scene: Value) -> Value {
        let world = place(cx.engine, cx.this).world;
        to_value(inverse(world).transform_point(from_value(&scene)))
    }

    /// Into `node`'s space; the scene's when `node` is null.
    #[ljos(invokable, name = "mapPositionToNode")]
    fn map_position_to_node(cx: &Cx, node: Option<ObjectId>, local: Value) -> Value {
        let e = cx.engine;
        let to = node.map_or(Mat4::IDENTITY, |n| inverse(place(e, n).world));
        to_value((to * place(e, cx.this).world).transform_point(from_value(&local)))
    }

    #[ljos(invokable, name = "mapPositionFromNode")]
    fn map_position_from_node(cx: &Cx, node: Option<ObjectId>, position: Value) -> Value {
        let e = cx.engine;
        let from = node.map_or(Mat4::IDENTITY, |n| place(e, n).world);
        let to = inverse(place(e, cx.this).world);
        to_value((to * from).transform_point(from_value(&position)))
    }

    /// Turned only: a direction is not moved by a node's place or
    /// stretched by its scale, and keeps its length.
    #[ljos(invokable, name = "mapDirectionToScene")]
    fn map_direction_to_scene(cx: &Cx, local: Value) -> Value {
        let turn = place(cx.engine, cx.this).rotation;
        to_value(turn.rotate(from_value(&local)))
    }

    #[ljos(invokable, name = "mapDirectionFromScene")]
    fn map_direction_from_scene(cx: &Cx, scene: Value) -> Value {
        let turn = place(cx.engine, cx.this).rotation;
        to_value(turn.conjugate().rotate(from_value(&scene)))
    }

    #[ljos(invokable, name = "mapDirectionToNode")]
    fn map_direction_to_node(cx: &Cx, node: Option<ObjectId>, local: Value) -> Value {
        let e = cx.engine;
        let to = node.map_or(Quat::IDENTITY, |n| place(e, n).rotation.conjugate());
        to_value(to.rotate(place(e, cx.this).rotation.rotate(from_value(&local))))
    }

    #[ljos(invokable, name = "mapDirectionFromNode")]
    fn map_direction_from_node(cx: &Cx, node: Option<ObjectId>, direction: Value) -> Value {
        let e = cx.engine;
        let from = node.map_or(Quat::IDENTITY, |n| place(e, n).rotation);
        let to = place(e, cx.this).rotation.conjugate();
        to_value(to.rotate(from.rotate(from_value(&direction))))
    }

    /// Adds a turn of `degrees` about `axis`, an axis of this node's own
    /// space, its parent's or the scene's.
    #[ljos(invokable)]
    fn rotate(cx: &Cx, degrees: f64, axis: Value, space: i32) {
        let (e, me) = (cx.engine, cx.this);
        let axis = from_value(&axis);
        let Ok(current) = e.get(me, Node::ROTATION) else {
            return;
        };
        let current = quat(current);
        let axis = match space {
            // Turns are composed in the parent's space: a scene axis is
            // turned back by what the parents turn, a local one by what
            // the node turns.
            2 => {
                let parent = parent_node(e, me).map_or(Quat::IDENTITY, |p| place(e, p).rotation);
                parent.conjugate().rotate(axis)
            }
            0 => current.rotate(axis),
            _ => axis,
        };
        let turn = Quat::from_axis_angle(axis, (degrees as f32).to_radians());
        host_write(e, me, Node::ROTATION, quaternion(turn * current));
    }
}

/// The view a camera is in, walking up its parents.
fn view_of(e: &Engine, camera: ObjectId) -> Option<ObjectId> {
    let mut at = parent(e, camera);
    while let Some(o) = at {
        if e.is::<View3D>(o) {
            return Some(o);
        }
        at = parent(e, o);
    }
    None
}

/// The camera `me` over the view it is declared in. A camera outside any
/// view maps onto a square viewport one unit across.
fn viewport(e: &Engine, me: ObjectId) -> Option<Viewport> {
    let camera = crate::scene::camera(e, me)?;
    let (w, h) = view_of(e, me).map_or((1.0, 1.0), |v| crate::view::size(e, v));
    Viewport::new(&camera, place(e, me).world, w, h)
}

#[ljos_impl]
impl Camera {
    /// A scene position in the viewport: 0 to 1 from its top left, and the
    /// distance past the near clip plane. The origin where it cannot be
    /// mapped.
    #[ljos(invokable, name = "mapToViewport")]
    fn map_to_viewport(cx: &Cx, scene: Value) -> Value {
        let Some(v) = viewport(cx.engine, cx.this) else {
            return to_value(Vec3::ZERO);
        };
        let (w, h) = v.size();
        let at = v.from_scene(from_value(&scene));
        to_value(at.map_or(Vec3::ZERO, |p| Vec3::new(p.x / w, p.y / h, p.z)))
    }

    #[ljos(invokable, name = "mapFromViewport")]
    fn map_from_viewport(cx: &Cx, viewport_position: Value) -> Value {
        let Some(v) = viewport(cx.engine, cx.this) else {
            return to_value(Vec3::ZERO);
        };
        let (w, h) = v.size();
        let p = from_value(&viewport_position);
        to_value(
            v.to_scene(Vec3::new(p.x * w, p.y * h, p.z))
                .unwrap_or(Vec3::ZERO),
        )
    }

    /// Turns the camera to look at a node or a scene position, keeping
    /// its up towards the scene's +Y.
    #[ljos(invokable, name = "lookAt")]
    fn look_at(cx: &Cx, target: Value) {
        let (e, me) = (cx.engine, cx.this);
        let at = match &target {
            Value::Object(o) => place(e, *o).world.translation(),
            v => from_value(v),
        };
        let from = place(e, me).world.translation();
        aim(e, me, from, at);
    }
}

/// Turns `me`, which stands at `from` in the scene, to look along -Z at
/// `at`, keeping its up towards the scene's +Y: a rotation about X and Y
/// only.
pub(crate) fn aim(e: &Engine, me: ObjectId, from: Vec3, at: Vec3) {
    let parent = parent_node(e, me).map_or(Place::SCENE, |p| place(e, p));
    let d = parent.rotation.conjugate().rotate(at - from);
    if d.length() <= f32::EPSILON {
        return;
    }
    let yaw = (-d.x).atan2(-d.z).to_degrees();
    let pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt()).to_degrees();
    host_write(
        e,
        me,
        Node::EULER_ROTATION,
        Vector3d {
            x: pitch,
            y: yaw,
            z: 0.0,
        },
    );
}
