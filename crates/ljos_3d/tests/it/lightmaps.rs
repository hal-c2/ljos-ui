//! A baked lightmap drawn: a wall baked with a box in front of it keeps
//! the box's shadow once the box is gone, and the light baked whole does
//! not light it again. An orthographic camera at a magnification of 1
//! makes one scene unit one pixel, with the origin in the middle.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ljos_3d::lightmap;
use ljos_3d::math::Vec3;
use ljos_3d::{
    Background, BakeMode, BakedLighting, Camera, Color, DefaultMaterial, Environment, Light,
    Lightmapper, Material, MeshSource, Model, Node, NodeKind, Primitive, Scene, Transform,
};

use crate::device::offscreen;

pub(crate) const SIDE: u32 = 200;

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform {
        position: Vec3::new(x, y, z),
        ..Transform::default()
    }
}

/// A white wall 400 across facing the camera, a box in front of its middle
/// and a light shining straight at it, at half brightness, baked whole.
pub(crate) fn scene() -> (Scene, ljos_3d::NodeId, ljos_3d::NodeId) {
    let mut scene = Scene::new();
    scene.set_environment(Environment {
        background: Background::Color(Color::BLACK),
        lightmapper: Some(Lightmapper {
            indirect: false,
            texels_per_unit: 0.25,
            denoise_sigma: 0.0,
            ..Lightmapper::default()
        }),
        ..Environment::default()
    });
    let camera = scene.add(
        None,
        Node::new(NodeKind::Camera(Camera::Orthographic {
            clip_near: 10.0,
            clip_far: 10000.0,
            horizontal_magnification: 1.0,
            vertical_magnification: 1.0,
            frustum_culling: false,
        }))
        .with_transform(at(0.0, 0.0, 600.0)),
    );
    scene.set_camera(Some(camera));
    let mut wall = Node::new(NodeKind::Model(Model {
        mesh: MeshSource::Primitive(Primitive::Rectangle),
        material: Material::Default(DefaultMaterial::default()),
    }))
    .with_transform(Transform {
        scale: Vec3::new(4.0, 4.0, 1.0),
        ..Transform::default()
    });
    wall.baked = Some(BakedLighting {
        key: Some(Arc::from("wall")),
        ..BakedLighting::default()
    });
    let wall = scene.add(None, wall);
    let mut block = Node::new(NodeKind::Model(Model {
        mesh: MeshSource::Primitive(Primitive::Cube),
        material: Material::Default(DefaultMaterial::default()),
    }))
    .with_transform(at(0.0, 0.0, 100.0));
    block.baked = Some(BakedLighting::default());
    let block = scene.add(None, block);
    // A directional light shines down its -Z: at the wall.
    let mut sun = Node::new(NodeKind::Light(Light::Directional {
        color: Color::WHITE,
        ambient_color: Color::BLACK,
        brightness: 0.5,
    }));
    sun.bake_mode = BakeMode::All;
    scene.add(None, sun);
    (scene, wall, block)
}

/// The sRGB byte a linear value is written as.
pub(crate) fn srgb(linear: f32) -> f32 {
    let c = linear.clamp(0.0, 1.0);
    255.0
        * if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
}

#[test]
fn a_wall_drawn_with_its_lightmap_keeps_the_shadow_and_is_not_lit_twice() {
    let Some(mut gpu) = offscreen() else { return };
    let (mut scene, wall, block) = scene();
    let baked = lightmap::bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
    let entry = baked.lightmaps.get("wall").unwrap();
    // The box gone, the wall drawn by its baked mesh and map.
    scene.node_mut(block).unwrap().visible = false;
    let node = scene.node_mut(wall).unwrap();
    if let NodeKind::Model(model) = &mut node.kind {
        model.mesh = MeshSource::Custom(Arc::new(lightmap::geometry(&entry.mesh)));
    }
    node.baked.as_mut().unwrap().lightmap = Some(lightmap::texture(entry));
    let picture = gpu.render(&scene, SIDE, SIDE).unwrap();
    let pixel = |x: u32, y: u32| picture.pixel(x, y);
    // Half the light, once: the light baked whole is in the map alone.
    let lit = pixel(20, 20);
    assert!(
        (f32::from(lit[0]) - srgb(0.5)).abs() <= 4.0,
        "the lit wall is half lit, not lit again: {lit:?}"
    );
    // The box's shadow, in the middle, where nothing stands now.
    let shaded = pixel(SIDE / 2, SIDE / 2);
    assert!(shaded[0] <= 4, "the box's baked shadow stays: {shaded:?}");
}

#[test]
fn a_light_baked_only_for_its_bounces_still_lights_the_wall_as_it_draws() {
    let Some(mut gpu) = offscreen() else { return };
    let (mut scene, wall, block) = scene();
    // The light's direct part stays live: only what bounces is baked.
    let sun = scene
        .walk()
        .into_iter()
        .find(|(_, n, _)| matches!(n.kind, NodeKind::Light(_)))
        .map(|(id, _, _)| id)
        .unwrap();
    scene.node_mut(sun).unwrap().bake_mode = BakeMode::Indirect;
    let baked = lightmap::bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
    let entry = baked.lightmaps.get("wall").unwrap();
    scene.node_mut(block).unwrap().visible = false;
    let node = scene.node_mut(wall).unwrap();
    if let NodeKind::Model(model) = &mut node.kind {
        model.mesh = MeshSource::Custom(Arc::new(lightmap::geometry(&entry.mesh)));
    }
    node.baked.as_mut().unwrap().lightmap = Some(lightmap::texture(entry));
    let picture = gpu.render(&scene, SIDE, SIDE).unwrap();
    // Lit as it draws, the box gone: no shadow in the middle.
    let middle = picture.pixel(SIDE / 2, SIDE / 2);
    assert!(
        (f32::from(middle[0]) - srgb(0.5)).abs() <= 4.0,
        "the live light lights the middle: {middle:?}"
    );
}

#[cfg(feature = "snippets")]
#[test]
fn a_custom_shader_that_reads_no_map_keeps_its_live_lights() {
    let Some(mut gpu) = offscreen() else { return };
    let (mut scene, wall, block) = scene();
    let baked = lightmap::bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
    let entry = baked.lightmaps.get("wall").unwrap();
    scene.node_mut(block).unwrap().visible = false;
    let program = ljos_3d::snippet::material(
        None,
        Some("void MAIN() { BASE_COLOR = vec4(1.0); }"),
        true,
        &[],
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let node = scene.node_mut(wall).unwrap();
    if let NodeKind::Model(model) = &mut node.kind {
        model.mesh = MeshSource::Custom(Arc::new(lightmap::geometry(&entry.mesh)));
        model.material = Material::Custom(ljos_3d::CustomMaterial::new(Arc::new(program)));
    }
    let live = gpu.render(&scene, SIDE, SIDE).unwrap();
    let node = scene.node_mut(wall).unwrap();
    node.baked.as_mut().unwrap().lightmap = Some(lightmap::texture(entry));
    let picture = gpu.render(&scene, SIDE, SIDE).unwrap();
    // The shader adds no baked light, so the light baked whole still
    // lights it as it draws: as it does with no map, never black.
    let (want, got) = (
        live.pixel(SIDE / 2, SIDE / 2),
        picture.pixel(SIDE / 2, SIDE / 2),
    );
    assert!(want[0] > 32, "the live light lights the wall: {want:?}");
    assert!(
        (i32::from(got[0]) - i32::from(want[0])).abs() <= 2,
        "the map leaves a custom shader's wall lit as it draws: {got:?}, not {want:?}"
    );
}
