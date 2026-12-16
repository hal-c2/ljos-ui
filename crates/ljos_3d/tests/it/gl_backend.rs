//! What WebGL 2 draws, drawn on wgpu's GL backend, which numbers every
//! texture of a pipeline layout, in every stage, into one table of 16
//! (#1464). A layout of 17 panics there however few a stage samples, and
//! a browser's View3D falls back from the GPU renderer. The heaviest
//! layouts are a lightmapped model's, and its wireframe's, which also
//! binds the corners of its triangles.
//!
//! On a machine with no GL adapter the tests say SKIPPED.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ljos_3d::offscreen::Offscreen;
use ljos_3d::{BakeMode, MeshSource, NodeKind, Scene, lightmap};

use crate::device::{gl, offscreen};
use crate::lightmaps::{SIDE, scene, srgb};

/// The scene of lightmaps.rs with its wall baked and drawn by its baked
/// mesh and map, the box gone; the light baked as `mode` says.
fn baked_wall(mode: BakeMode) -> Scene {
    let (mut scene, wall, block) = scene();
    let sun = scene
        .walk()
        .into_iter()
        .find(|(_, n, _)| matches!(n.kind, NodeKind::Light(_)))
        .map(|(id, _, _)| id)
        .unwrap();
    scene.node_mut(sun).unwrap().bake_mode = mode;
    let baked = lightmap::bake(&scene, &AtomicBool::new(false), &mut |_| {}).unwrap();
    let entry = baked.lightmaps.get("wall").unwrap();
    scene.node_mut(block).unwrap().visible = false;
    let node = scene.node_mut(wall).unwrap();
    if let NodeKind::Model(model) = &mut node.kind {
        model.mesh = MeshSource::Custom(Arc::new(lightmap::geometry(&entry.mesh)));
    }
    node.baked.as_mut().unwrap().lightmap = Some(lightmap::texture(entry));
    scene
}

fn wireframe(scene: &mut Scene) {
    let mut environment = scene.environment().clone();
    environment.debug.wireframe = true;
    scene.set_environment(environment);
}

#[test]
fn a_lightmapped_wall_draws_on_gl_with_its_map() {
    let Some(mut gpu) = gl() else { return };
    let picture = gpu.render(&baked_wall(BakeMode::All), SIDE, SIDE).unwrap();
    // As lightmaps.rs has it on any other backend: half the light, from
    // the map, and the box's shadow where it stood.
    let lit = picture.pixel(20, 20);
    assert!(
        (f32::from(lit[0]) - srgb(0.5)).abs() <= 4.0,
        "the map lights the wall on {}: {lit:?}",
        gpu.adapter.name
    );
    let shaded = picture.pixel(SIDE / 2, SIDE / 2);
    assert!(shaded[0] <= 4, "the box's baked shadow stays: {shaded:?}");
}

#[test]
fn a_lightmapped_walls_wireframe_draws_on_gl() {
    let Some(mut gpu) = gl() else { return };
    edges_of_a_lightmapped_wall(&mut gpu);
}

#[test]
fn a_lightmapped_walls_wireframe_draws_on_any_backend() {
    // Not GL's alone: the edges were drawn from the mesh's own second
    // buffer, as long as its triangles' corners, for want of their own.
    let Some(mut gpu) = offscreen() else { return };
    edges_of_a_lightmapped_wall(&mut gpu);
}

fn edges_of_a_lightmapped_wall(gpu: &mut Offscreen) {
    // The light live, so the edges have a colour of their own over the
    // black background.
    let mut scene = baked_wall(BakeMode::Indirect);
    wireframe(&mut scene);
    let picture = gpu.render(&scene, SIDE, SIDE).unwrap();
    let lit = (picture.pixels.chunks(4))
        .filter(|p| (f32::from(p[0]) - srgb(0.5)).abs() <= 4.0)
        .count();
    let all = (SIDE * SIDE) as usize;
    // The diagonal between the wall's two triangles crosses the picture;
    // the wall's outline is outside it.
    assert!(
        lit >= SIDE as usize / 2 && lit < all / 10,
        "the edges are drawn and nothing between them on {}: {lit} of {all} lit",
        gpu.adapter.name
    );
}

#[cfg(feature = "snippets")]
#[test]
fn a_lightmapped_custom_materials_wireframe_draws_on_gl() {
    let Some(mut gpu) = gl() else { return };
    let mut scene = baked_wall(BakeMode::Indirect);
    let program = ljos_3d::snippet::material(
        None,
        Some("void MAIN() { BASE_COLOR = vec4(1.0); }"),
        true,
        &[],
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let wall = (scene.walk().into_iter())
        .find(|(_, n, _)| n.baked.as_ref().is_some_and(|b| b.lightmap.is_some()))
        .map(|(id, _, _)| id)
        .unwrap();
    if let NodeKind::Model(model) = &mut scene.node_mut(wall).unwrap().kind {
        model.material = ljos_3d::Material::Custom(ljos_3d::CustomMaterial::new(Arc::new(program)));
    }
    let filled = gpu.render(&scene, SIDE, SIDE).unwrap();
    wireframe(&mut scene);
    let edges = gpu.render(&scene, SIDE, SIDE).unwrap();
    let lit = |p: &ljos_3d::offscreen::Rgba| p.pixels.chunks(4).filter(|p| p[0] > 32).count();
    let all = (SIDE * SIDE) as usize;
    assert!(
        lit(&filled) > all / 2,
        "the live light lights the wall on {}",
        gpu.adapter.name
    );
    assert!(
        lit(&edges) >= SIDE as usize / 2 && lit(&edges) < all / 10,
        "the edges alone are drawn: {} of {all} lit",
        lit(&edges)
    );
}
