//! `View3D.pick` and its kin, and the `PickResult` they give.
//!
//! A pick reads the scene afresh, untracked, so a binding that calls one
//! does not follow every node of the scene; the scene is the one the
//! view draws, so a model is picked where it is drawn.

use std::collections::HashMap;
use std::sync::Arc;

use ljos::item::ljos_3d::pick::{self, Hit, Ray, Viewport};
use ljos::item::ljos_3d::{NodeId, Scene};
use ljos::item::{self, Item, kurbo, ljos_3d::math::Vec3};
use ljos::prelude::*;

use crate::space::{from_value, to_value};
use crate::{DefaultMaterial, Model, PrincipledMaterial, SpecularGlossyMaterial, View3D};

fn pick_result_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "HitType",
        vec![
            ("Null", hit_type::NULL),
            ("Model", hit_type::MODEL),
            ("Item", hit_type::ITEM),
        ],
    )]
}

pub(crate) mod hit_type {
    pub const NULL: i64 = 0;
    pub const MODEL: i64 = 1;
    pub const ITEM: i64 = 2;
}

/// `PickResult`: what a pick met. A pick gives a plain value with these
/// members; the type is there for its `HitType` enum.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "PickResult",
    extends = QtObject,
    enums = pick_result_enums,
    uncreatable
)]
pub struct PickResult {
    #[ljos(base)]
    pub object: QtObject,
}

/// The view's scene, read now without tracking, which object each of its
/// pickable models is, and whose items each rectangle that shows a node's
/// items shows (by the item that holds them).
struct Picking {
    scene: Scene,
    pickable: HashMap<NodeId, ObjectId>,
    holders: HashMap<NodeId, ObjectId>,
}

impl Picking {
    fn read(e: &Engine, view: ObjectId) -> Picking {
        e.untrack(|| {
            let built = crate::scene::build_with_ids(e, view);
            let mut pickable = HashMap::new();
            let mut holders = HashMap::new();
            for (id, obj) in built
                .ids
                .into_iter()
                .map(|(obj, id)| (id, obj))
                .chain(built.loaded)
            {
                if e.is::<Item>(obj) {
                    holders.insert(id, obj);
                } else if e.is::<Model>(obj) && item::prop(e, obj, Model::PICKABLE) {
                    pickable.insert(id, obj);
                }
            }
            Picking {
                scene: built.scene,
                pickable,
                holders,
            }
        })
    }

    fn hits(&self, ray: Option<Ray>) -> Vec<Value> {
        let Some(ray) = ray else {
            return Vec::new();
        };
        pick::pick(&self.scene, &ray, |id| self.pickable.contains_key(&id))
            .iter()
            .filter_map(|h| Some(result(Some((self.pickable.get(&h.node)?, h)))))
            .collect()
    }

    fn viewport(&self, e: &Engine, view: ObjectId) -> Option<Viewport> {
        let (w, h) = crate::view::size(e, view);
        Viewport::of_scene(&self.scene, w, h)
    }
}

/// `View3D`'s pointer portal: the item shown under a point of the view and
/// the point of it there. Items in a node take the pointer where they are
/// drawn; an item a pickable model shows through its first material's
/// colour map takes it where the model shows it.
pub(crate) fn item_under(
    e: &Engine,
    view: ObjectId,
    at: kurbo::Point,
) -> Option<(ObjectId, kurbo::Point)> {
    let p = Picking::read(e, view);
    let ray = p.viewport(e, view)?.ray(at.x as f32, at.y as f32)?;
    let shown = |id| p.pickable.contains_key(&id) || p.holders.contains_key(&id);
    let hit = pick::pick(&p.scene, &ray, shown).into_iter().next()?;
    if let Some(&holder) = p.holders.get(&hit.node) {
        return Some((holder, crate::items::point_at(e, view, holder, hit.uv)?));
    }
    let model = *p.pickable.get(&hit.node)?;
    let texture = e.untrack(|| {
        let material = crate::scene::list(e, model, Model::MATERIALS.index)
            .into_iter()
            .next()?;
        if e.is::<DefaultMaterial>(material) {
            item::prop(e, material, DefaultMaterial::DIFFUSE_MAP)
        } else if e.is::<PrincipledMaterial>(material) {
            item::prop(e, material, PrincipledMaterial::BASE_COLOR_MAP)
        } else if e.is::<SpecularGlossyMaterial>(material) {
            item::prop(e, material, SpecularGlossyMaterial::ALBEDO_MAP)
        } else {
            None
        }
    })?;
    crate::texture::item_at(e, texture, hit.uv)
}

fn result(hit: Option<(&ObjectId, &Hit)>) -> Value {
    let v2 = |[x, y]: [f32; 2]| Value::Vector2d(ljos::ljos_engine::Vector2d { x, y });
    let Some((obj, h)) = hit else {
        let zero = to_value(Vec3::ZERO);
        return Value::map([
            ("objectHit", Value::Null),
            ("distance", Value::Real(0.0)),
            ("scenePosition", zero.clone()),
            ("position", zero.clone()),
            ("sceneNormal", zero.clone()),
            ("normal", zero),
            ("uvPosition", v2([0.0, 0.0])),
            ("instanceIndex", Value::Int(-1)),
            ("hitType", Value::Int(hit_type::NULL as i32)),
            ("itemHit", Value::Null),
        ]);
    };
    Value::map([
        ("objectHit", Value::Object(*obj)),
        ("distance", Value::Real(f64::from(h.distance))),
        ("scenePosition", to_value(h.scene_position)),
        ("position", to_value(h.position)),
        ("sceneNormal", to_value(h.scene_normal)),
        ("normal", to_value(h.normal)),
        ("uvPosition", v2(h.uv)),
        (
            "instanceIndex",
            Value::Int(h.instance.map_or(-1, |i| i as i32)),
        ),
        ("hitType", Value::Int(hit_type::MODEL as i32)),
        ("itemHit", Value::Null),
    ])
}

fn first(mut hits: Vec<Value>) -> Value {
    if hits.is_empty() {
        result(None)
    } else {
        hits.swap_remove(0)
    }
}

fn ray_of(origin: &Value, direction: &Value) -> Option<Ray> {
    Ray::new(from_value(origin), from_value(direction))
}

#[ljos_impl]
impl View3D {
    /// What was bound to `scene` before now is told of the node by its
    /// change.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let node = cx
            .engine
            .create_native(crate::Node::default(), Some(cx.this))?;
        crate::helpers::bind_render_stats(cx.engine, cx.this)?;
        cx.engine.set_internal(cx.this, View3D::SCENE, Some(node))
    }

    /// The nearest pickable model under a point of the view.
    #[ljos(invokable)]
    fn pick(cx: &Cx, x: f64, y: f64) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let p = Picking::read(e, me);
        let ray = p.viewport(e, me).and_then(|v| v.ray(x as f32, y as f32));
        first(p.hits(ray))
    }

    /// Every pickable model under a point of the view, nearest first.
    #[ljos(invokable, name = "pickAll")]
    fn pick_all(cx: &Cx, x: f64, y: f64) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let p = Picking::read(e, me);
        let ray = p.viewport(e, me).and_then(|v| v.ray(x as f32, y as f32));
        Value::List(Arc::new(p.hits(ray)))
    }

    /// The nearest pickable model on a ray from a scene position.
    #[ljos(invokable, name = "rayPick")]
    fn ray_pick(cx: &Cx, origin: Value, direction: Value) -> Value {
        first(Picking::read(cx.engine, cx.this).hits(ray_of(&origin, &direction)))
    }

    #[ljos(invokable, name = "rayPickAll")]
    fn ray_pick_all(cx: &Cx, origin: Value, direction: Value) -> Value {
        let hits = Picking::read(cx.engine, cx.this).hits(ray_of(&origin, &direction));
        Value::List(Arc::new(hits))
    }

    /// A scene position as a point of the view, its z the distance past
    /// the camera's near clip plane. The origin where it cannot be mapped.
    #[ljos(invokable, name = "mapFrom3DScene")]
    fn map_from_3d_scene(cx: &Cx, scene: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let at = Picking::read(e, me)
            .viewport(e, me)
            .and_then(|v| v.from_scene(from_value(&scene)));
        to_value(at.unwrap_or(Vec3::ZERO))
    }

    #[ljos(invokable, name = "mapTo3DScene")]
    fn map_to_3d_scene(cx: &Cx, view: Value) -> Value {
        let (e, me) = (cx.engine, cx.this);
        let at = Picking::read(e, me)
            .viewport(e, me)
            .and_then(|v| v.to_scene(from_value(&view)));
        to_value(at.unwrap_or(Vec3::ZERO))
    }
}
