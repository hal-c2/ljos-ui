//! A wireframe drawn both ways on one device: its triangles outlined by
//! the rasteriser, and its edges as a line list, as a device that cannot
//! outline triangles (WebGL2, GLES) draws them. A line list's fragments
//! are always front facing, and RADV calls an outline's so too, so an edge
//! of a triangle seen from behind is shaded as its back only if the
//! vertices carry the side it shows.
//!
//! The square is the one of debug-settings.feature's "The edges of a
//! square turned away are shaded as its face":
//!
//!     View3D {
//!         width: 100; height: 100
//!         environment: SceneEnvironment {
//!             clearColor: "#000000"; backgroundMode: SceneEnvironment.Color
//!             debugSettings.wireframeEnabled: true
//!         }
//!         PerspectiveCamera { z: 300 }
//!         DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 20 }
//!         Model {
//!             source: "#Rectangle"; scale: Qt.vector3d(3, 3, 1); eulerRotation.y: 180
//!             materials: PrincipledMaterial { cullMode: Material.NoCulling }
//!         }
//!     }

use std::sync::Arc;

use ljos_3d::math::{Mat4, Quat, Vec3};
use ljos_3d::offscreen::{Offscreen, Rgba, read_back};
use ljos_3d::{
    Background, Camera, Color, CullMode, DebugView, Environment, Light, Material, MaterialOverride,
    MeshSource, Model, Node, NodeKind, Primitive, PrincipledMaterial, Scene, Skin, Target,
    Transform,
};

use crate::device::offscreen;

const SIDE: u32 = 100;
/// The back of a square turned away is shaded as a front turned to the
/// camera: its normal, flipped, points at it.
const TOWARDS: [u8; 3] = [0x80, 0x80, 0xff];
/// The back of a square facing the camera is shaded as a front turned
/// away: its normal, flipped, points from it.
const AWAY: [u8; 3] = [0x80, 0x80, 0x00];

/// The side's normal as a colour. Only a shaded material's fragment shader
/// has NORMAL, the one turned to the side shown (#1429); it draws the
/// colour as it is by writing it, made linear, past the lights, which the
/// default tonemap turns back.
#[cfg(feature = "snippets")]
const SIDE_COLOUR: &str = "vec3 side;\n\
     void MAIN() { side = normalize(NORMAL) * 0.5 + 0.5; }\n\
     void POST_PROCESS() { COLOR_SUM = vec4(qt_sRGBToLinear(side), 1.0); }";

fn square(override_: MaterialOverride, material: Material) -> Scene {
    square_turned(override_, material, 180.0)
}

/// The square turned `turn` degrees about y.
fn square_turned(override_: MaterialOverride, material: Material, turn: f32) -> Scene {
    let mut scene = Scene::new();
    scene.set_environment(Environment {
        background: Background::Color(Color::rgb(0.0, 0.0, 0.0)),
        debug: DebugView {
            wireframe: true,
            material_override: override_,
        },
        ..Environment::default()
    });
    let camera = scene.add(
        None,
        Node::new(NodeKind::Camera(Camera::PERSPECTIVE)).with_transform(Transform {
            position: Vec3::new(0.0, 0.0, 300.0),
            ..Transform::default()
        }),
    );
    scene.set_camera(Some(camera));
    scene.add(
        None,
        Node::new(NodeKind::Light(Light::DIRECTIONAL)).with_transform(Transform {
            rotation: Quat::from_euler_degrees(Vec3::new(-30.0, 20.0, 0.0)),
            ..Transform::default()
        }),
    );
    scene.add(
        None,
        Node::new(NodeKind::Model(Model {
            mesh: MeshSource::Primitive(Primitive::Rectangle),
            material,
        }))
        .with_transform(Transform {
            rotation: Quat::from_euler_degrees(Vec3::new(0.0, turn, 0.0)),
            scale: Vec3::new(3.0, 3.0, 1.0),
            ..Transform::default()
        }),
    );
    scene
}

fn principled() -> Material {
    Material::Principled(PrincipledMaterial {
        base_color: Color::rgb(0.25, 0.5, 0.75),
        metalness: 0.25,
        roughness: 0.6,
        emissive: [0.1, 0.2, 0.3],
        cull_mode: CullMode::None,
        ..PrincipledMaterial::default()
    })
}

/// The pixels the square's left edge lit on the middle row, and its top
/// edge on the middle column: the edges are a pixel or two wide, and where
/// each falls differs between the two ways a little.
fn edge_pixels(pic: &Rgba) -> Vec<[u8; 4]> {
    let mut lit = Vec::new();
    for x in 0..SIDE / 2 {
        let p = pic.pixel(x, SIDE / 2);
        if p[..3] != [0, 0, 0] {
            lit.push(p);
        }
    }
    for y in 0..SIDE / 2 {
        let p = pic.pixel(SIDE / 2, y);
        if p[..3] != [0, 0, 0] {
            lit.push(p);
        }
    }
    lit
}

/// The square drawn with its triangles outlined, where the device can,
/// then with its edges as lines.
fn both_ways(gpu: &mut Offscreen, scene: &Scene) -> [(&'static str, Rgba); 2] {
    gpu.renderer.set_polygon_lines(true);
    let outlined = gpu.render(scene, SIDE, SIDE).unwrap();
    gpu.renderer.set_polygon_lines(false);
    let lines = gpu.render(scene, SIDE, SIDE).unwrap();
    gpu.renderer.set_polygon_lines(true);
    [("outlined", outlined), ("lines", lines)]
}

/// The square drawn bottom row first, as GL keeps a picture, both ways,
/// each read back turned the right way up. Drawn so, the pipelines' front
/// face is turned, and the edges must turn their triangles' side with it.
fn both_ways_bottom_up(gpu: &mut Offscreen, scene: &Scene) -> [(&'static str, Rgba); 2] {
    let mut draw = |lines: bool| {
        gpu.renderer.set_polygon_lines(lines);
        let mut target = Target::new(&gpu.device, &gpu.renderer, [SIDE, SIDE]);
        target.draw_bottom_up(true);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.renderer
            .render(&gpu.device, &gpu.queue, &mut encoder, scene, &mut target);
        gpu.queue.submit([encoder.finish()]);
        assert!(
            target.drawn_bottom_up(),
            "a wireframe nothing reads is drawn bottom up"
        );
        let mut pic = read_back(&gpu.device, &gpu.queue, target.texture()).unwrap();
        let row = (pic.width * 4) as usize;
        let turned: Vec<u8> = pic.pixels.chunks(row).rev().flatten().copied().collect();
        pic.pixels = turned;
        pic
    };
    let outlined = draw(true);
    let lines = draw(false);
    gpu.renderer.set_polygon_lines(true);
    [("outlined", outlined), ("lines", lines)]
}

fn near(got: [u8; 4], want: [u8; 3], tolerance: u8) -> bool {
    (0..3).all(|i| got[i].abs_diff(want[i]) <= tolerance)
}

#[test]
fn the_edges_of_a_square_turned_away_show_its_normal_flipped_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = square(MaterialOverride::Normals, principled());
    for (way, pic) in both_ways(&mut gpu, &scene) {
        let lit = edge_pixels(&pic);
        assert!(!lit.is_empty(), "{way}: no edge drawn");
        // An edge pixel only partly covered is darker, never another hue.
        let brightest = lit.iter().max_by_key(|p| p[2]).unwrap();
        assert!(
            near(*brightest, TOWARDS, 8),
            "{way}: the edge is {brightest:?}, not {TOWARDS:?}: {lit:?}"
        );
    }
}

#[test]
fn the_edges_of_a_square_turned_away_show_its_normal_flipped_drawn_bottom_up() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = square(MaterialOverride::Normals, principled());
    for (way, pic) in both_ways_bottom_up(&mut gpu, &scene) {
        let lit = edge_pixels(&pic);
        assert!(!lit.is_empty(), "{way}: no edge drawn");
        let brightest = lit.iter().max_by_key(|p| p[2]).unwrap();
        assert!(
            near(*brightest, TOWARDS, 8),
            "{way}, bottom up: the edge is {brightest:?}, not {TOWARDS:?}: {lit:?}"
        );
    }
}

#[test]
fn the_edges_of_a_square_turned_away_are_lit_alike_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = square(MaterialOverride::None, principled());
    let [(_, outlined), (_, lines)] = both_ways(&mut gpu, &scene);
    let brightest = |pic: &Rgba| {
        let lit = edge_pixels(pic);
        *lit.iter()
            .max_by_key(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
            .expect("an edge drawn")
    };
    let (a, b) = (brightest(&outlined), brightest(&lines));
    assert!(
        near(b, [a[0], a[1], a[2]], 8),
        "drawn as lines, the edge is {b:?}; outlined, {a:?}"
    );
}

#[cfg(feature = "snippets")]
#[test]
fn a_custom_material_sees_the_side_an_edge_shows_both_ways() {
    use ljos_3d::{CustomMaterial, snippet};

    let Some(mut gpu) = offscreen() else { return };
    let program = snippet::material(None, Some(SIDE_COLOUR), true, &[], &[])
        .unwrap_or_else(|e| panic!("{e}"));
    let mut material = CustomMaterial::new(Arc::new(program));
    material.cull_mode = CullMode::None;
    let scene = square(MaterialOverride::None, Material::Custom(material));
    for (way, pic) in both_ways(&mut gpu, &scene) {
        let lit = edge_pixels(&pic);
        assert!(!lit.is_empty(), "{way}: no edge drawn");
        let brightest = lit.iter().max_by_key(|p| p[2]).unwrap();
        assert!(
            near(*brightest, TOWARDS, 8),
            "{way}: the edge is {brightest:?}, not {TOWARDS:?}: {lit:?}"
        );
    }
}

#[test]
fn a_kept_target_draws_again_when_the_edges_are_drawn_the_other_way() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = square(MaterialOverride::Normals, principled());
    let mut target = Target::new(&gpu.device, &gpu.renderer, [SIDE, SIDE]);
    let draw = |gpu: &mut Offscreen, target: &mut Target| {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let drew = gpu
            .renderer
            .render(&gpu.device, &gpu.queue, &mut encoder, &scene, target);
        gpu.queue.submit([encoder.finish()]);
        drew
    };
    assert!(draw(&mut gpu, &mut target));
    assert!(!draw(&mut gpu, &mut target), "nothing changed");
    gpu.renderer.set_polygon_lines(false);
    assert!(
        draw(&mut gpu, &mut target),
        "the edges drawn as lines are a picture of their own"
    );
    assert!(!draw(&mut gpu, &mut target), "nothing changed since");
    gpu.renderer.set_polygon_lines(false);
    assert!(!draw(&mut gpu, &mut target), "the same way again");
    // Models drawn apart rather than as one round their normals apart, so
    // turning batching is a setting of the picture's too.
    gpu.renderer.set_batching(false);
    assert!(
        draw(&mut gpu, &mut target),
        "models drawn apart are a picture of their own"
    );
    gpu.renderer.set_batching(false);
    assert!(!draw(&mut gpu, &mut target), "drawn apart again");
}

/// The strip of copies_and_skins.rs under an orthographic camera, one
/// scene unit a pixel, its top row's joint moved down past its foot and
/// aside, not turned: the two top triangles, each with corners on both
/// joints, are turned over, while every corner's normal still points at
/// the camera. Their bottom edge, (50.5, -0.5) to (70.5, -0.5), crosses
/// the middle of row 100 from column 150 to 170, clear of the strip's
/// own square.
fn strip_turned_over(material: Material, override_: MaterialOverride) -> Scene {
    let mut scene = Scene::new();
    scene.set_environment(Environment {
        background: Background::Color(Color::rgb(0.0, 0.0, 0.0)),
        debug: DebugView {
            wireframe: true,
            material_override: override_,
        },
        ..Environment::default()
    });
    let camera = scene.add(
        None,
        Node::new(NodeKind::Camera(Camera::Orthographic {
            clip_near: 10.0,
            clip_far: 10000.0,
            horizontal_magnification: 1.0,
            vertical_magnification: 1.0,
            frustum_culling: true,
        }))
        .with_transform(Transform {
            position: Vec3::new(0.0, 0.0, 600.0),
            ..Transform::default()
        }),
    );
    scene.set_camera(Some(camera));
    let hip = scene.add(None, Node::new(NodeKind::Group));
    let knee = scene.add(
        None,
        Node::new(NodeKind::Group).with_transform(Transform {
            position: Vec3::new(60.5, -50.5, 0.0),
            ..Transform::default()
        }),
    );
    let mut node = Node::new(NodeKind::Model(Model {
        mesh: MeshSource::Custom(Arc::new(crate::copies_and_skins::strip())),
        material,
    }));
    node.skin = Some(Skin {
        joints: vec![hip, knee],
        inverse_bind: Arc::from([
            Mat4::IDENTITY,
            Mat4::from_trs(Vec3::new(0.0, -50.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        ]),
    });
    scene.add(None, node);
    scene
}

const STRIP_SIDE: u32 = 200;

/// The brightest pixel the turned-over triangles' bottom edge lit, a row
/// or so either way of where it runs.
fn turned_over_edge(pic: &Rgba) -> Option<[u8; 4]> {
    (97..=103)
        .map(|y| pic.pixel(160, y))
        .filter(|p| p[..3] != [0, 0, 0])
        .max_by_key(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
}

fn strip_both_ways(gpu: &mut Offscreen, scene: &Scene) -> [(&'static str, Rgba); 2] {
    gpu.renderer.set_polygon_lines(true);
    let outlined = gpu.render(scene, STRIP_SIDE, STRIP_SIDE).unwrap();
    gpu.renderer.set_polygon_lines(false);
    let lines = gpu.render(scene, STRIP_SIDE, STRIP_SIDE).unwrap();
    gpu.renderer.set_polygon_lines(true);
    [("outlined", outlined), ("lines", lines)]
}

#[test]
fn the_edges_of_triangles_their_joints_turned_over_show_their_back_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = strip_turned_over(principled(), MaterialOverride::Normals);
    for (way, pic) in strip_both_ways(&mut gpu, &scene) {
        let edge = turned_over_edge(&pic).unwrap_or_else(|| panic!("{way}: no edge drawn"));
        assert!(
            near(edge, AWAY, 8),
            "{way}: the edge is {edge:?}, not {AWAY:?}"
        );
    }
}

#[cfg(feature = "snippets")]
fn normal_colour(vertex: Option<&str>) -> Material {
    use ljos_3d::{CustomMaterial, snippet};

    let program = snippet::material(vertex, Some(SIDE_COLOUR), true, &[], &[])
        .unwrap_or_else(|e| panic!("{e}"));
    let mut material = CustomMaterial::new(Arc::new(program));
    material.cull_mode = CullMode::None;
    Material::Custom(material)
}

#[cfg(feature = "snippets")]
#[test]
fn a_custom_material_sees_the_side_a_skin_turned_an_edge_to_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    let scene = strip_turned_over(normal_colour(None), MaterialOverride::None);
    for (way, pic) in strip_both_ways(&mut gpu, &scene) {
        let edge = turned_over_edge(&pic).unwrap_or_else(|| panic!("{way}: no edge drawn"));
        assert!(
            near(edge, AWAY, 8),
            "{way}: the edge is {edge:?}, not {AWAY:?}"
        );
    }
}

#[cfg(feature = "snippets")]
#[test]
fn a_custom_material_s_vertex_program_turns_an_edge_s_side_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    // Turned half about y by its own program, the square facing the camera
    // shows it its back; the normal is left as the mesh has it.
    let material = normal_colour(Some(
        "void MAIN() { VERTEX = vec3(-VERTEX.x, VERTEX.y, -VERTEX.z); }",
    ));
    let scene = square_turned(MaterialOverride::None, material, 0.0);
    for (way, pic) in both_ways(&mut gpu, &scene) {
        let lit = edge_pixels(&pic);
        assert!(!lit.is_empty(), "{way}: no edge drawn");
        let brightest = lit
            .iter()
            .max_by_key(|p| u32::from(p[0]) + u32::from(p[1]))
            .unwrap();
        assert!(
            near(*brightest, AWAY, 8),
            "{way}: the edge is {brightest:?}, not {AWAY:?}: {lit:?}"
        );
    }
}

#[cfg(feature = "snippets")]
#[test]
fn a_vertex_program_s_global_starts_again_for_each_corner_both_ways() {
    let Some(mut gpu) = offscreen() else { return };
    // A declaration of several is not given its values before `MAIN` by
    // the wrapper. Started again for each corner, `n` is 1 in every run
    // and the square is only turned, as the program without it turns it;
    // carried over, the corners run after the vertex's own would be moved
    // a thousand units up and two thousand, and disagree on its side.
    let counted = normal_colour(Some(
        "float n = 0.0, unused = 0.0;\n\
         void MAIN() { n += 1.0; VERTEX = vec3(-VERTEX.x, VERTEX.y + (n - 1.0) * 1000.0, -VERTEX.z); }",
    ));
    let plain = normal_colour(Some(
        "void MAIN() { VERTEX = vec3(-VERTEX.x, VERTEX.y, -VERTEX.z); }",
    ));
    let counted = both_ways(
        &mut gpu,
        &square_turned(MaterialOverride::None, counted, 0.0),
    );
    let plain = both_ways(&mut gpu, &square_turned(MaterialOverride::None, plain, 0.0));
    for ((way, got), (_, want)) in counted.iter().zip(&plain) {
        let (got, want) = (edge_pixels(got), edge_pixels(want));
        assert!(!want.is_empty(), "{way}: no edge drawn");
        assert_eq!(got, want, "{way}: the corners disagree");
    }
}
