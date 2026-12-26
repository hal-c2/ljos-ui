use ljos::item::ljos_3d::{Background, Camera, Lighting, Material, NodeKind};
use ljos::prelude::*;

use super::*;

fn load(qml: &str) -> (Engine, ObjectId) {
    let e = ljos::engine();
    register(&e);
    let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
    project.add("Main", format!("import QtQuick\nimport QtQuick3D\n{qml}\n"));
    let compiled = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .expect("created");
    (e, root)
}

/// The object the root's property `name` holds.
fn named(e: &Engine, root: ObjectId, name: &str) -> ObjectId {
    e.read_by_name(root, name)
        .as_object()
        .unwrap_or_else(|| panic!("no object in {name}"))
}

const SCENE: &str = r##"
View3D {
    property QtObject camera_: camera
    property QtObject sun_: sun
    property QtObject cube_: cube
    width: 100; height: 100
    environment: SceneEnvironment {
        clearColor: "#202020"; backgroundMode: SceneEnvironment.Color
    }
    PerspectiveCamera { id: camera; z: 300 }
    DirectionalLight { id: sun }
    Node {
        Model {
            id: cube; source: "#Cube"
            materials: DefaultMaterial {
                lighting: DefaultMaterial.NoLighting; diffuseColor: "red"
            }
        }
    }
}
"##;

#[test]
fn the_nodes_declared_in_a_view_are_its_scene() {
    let (e, view) = load(SCENE);
    let s = scene::build(&e, view);
    let kinds: Vec<_> = s.walk().iter().map(|(_, n, _)| n.kind.clone()).collect();
    assert_eq!(kinds.len(), 4, "{kinds:?}");
    assert!(matches!(
        kinds[0],
        NodeKind::Camera(Camera::Perspective { .. })
    ));
    assert!(matches!(kinds[1], NodeKind::Light(_)));
    assert!(matches!(kinds[2], NodeKind::Group));
    let NodeKind::Model(m) = &kinds[3] else {
        panic!("{:?}", kinds[3]);
    };
    let Material::Default(d) = &m.material else {
        panic!("{:?}", m.material);
    };
    assert_eq!(d.lighting, Lighting::None);
    assert_eq!((d.diffuse_color.r, d.diffuse_color.g), (1.0, 0.0));
    let (_, camera) = s.active_camera().expect("a camera");
    assert_eq!(camera.translation().z, 300.0);
    assert!(matches!(s.environment().background, Background::Color(_)));
}

#[test]
fn a_walk_that_comes_out_the_same_keeps_its_scene() {
    let (e, view) = load(SCENE);
    let a = scene::build(&e, view);
    let b = scene::build(&e, view);
    assert!(a.same_as(&b));
    e.write_by_name(named(&e, view, "cube_"), "x", Value::from(10.0))
        .expect("written");
    assert!(!a.same_as(&scene::build(&e, view)));
}

#[test]
fn x_and_position_follow_each_other() {
    let (e, view) = load(SCENE);
    let cube = named(&e, view, "cube_");
    e.write_by_name(cube, "x", Value::from(5.0)).expect("x");
    assert_eq!(
        e.get(cube, Node::POSITION).expect("position"),
        Vector3d {
            x: 5.0,
            y: 0.0,
            z: 0.0
        }
    );
    e.set(
        cube,
        Node::POSITION,
        Vector3d {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
    )
    .expect("position");
    let xyz = [Node::X, Node::Y, Node::Z].map(|p| e.get(cube, p).expect("axis"));
    assert_eq!(xyz, [1.0, 2.0, 3.0]);
}

#[test]
fn euler_rotation_and_rotation_follow_each_other() {
    let (e, view) = load(SCENE);
    let cube = named(&e, view, "cube_");
    e.set(
        cube,
        Node::EULER_ROTATION,
        Vector3d {
            x: 0.0,
            y: 90.0,
            z: 0.0,
        },
    )
    .expect("euler");
    let q = e.get(cube, Node::ROTATION).expect("rotation");
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(
        (q.scalar - half).abs() < 1e-5 && (q.y - half).abs() < 1e-5,
        "{q:?}"
    );
    // About X by 90°: (cos 45°, sin 45°, 0, 0).
    e.set(
        cube,
        Node::ROTATION,
        Quaternion {
            scalar: half,
            x: half,
            y: 0.0,
            z: 0.0,
        },
    )
    .expect("rotation");
    let d = e.get(cube, Node::EULER_ROTATION).expect("euler");
    assert!(
        (d.x - 90.0).abs() < 1e-3 && d.y.abs() < 1e-3 && d.z.abs() < 1e-3,
        "{d:?}"
    );
}

#[test]
fn a_binding_on_x_stays_when_position_follows() {
    let (e, root) = load(
        r#"View3D { property real at: 4
               property QtObject m_: m
               Model { id: m; x: at } }"#,
    );
    let m = named(&e, root, "m_");
    assert_eq!(e.get(m, Node::POSITION).expect("position").x, 4.0);
    e.write_by_name(root, "at", Value::from(7.0)).expect("at");
    assert_eq!(e.get(m, Node::POSITION).expect("position").x, 7.0);
}

#[test]
fn the_types_start_from_the_documented_values() {
    let (e, view) = load(SCENE);
    let camera = named(&e, view, "camera_");
    assert_eq!(
        e.get(camera, PerspectiveCamera::FIELD_OF_VIEW).ok(),
        Some(60.0)
    );
    assert_eq!(e.get(camera, PerspectiveCamera::CLIP_NEAR).ok(), Some(10.0));
    assert_eq!(
        e.get(camera, PerspectiveCamera::CLIP_FAR).ok(),
        Some(10000.0)
    );
    let sun = named(&e, view, "sun_");
    assert_eq!(e.get(sun, Light::BRIGHTNESS).ok(), Some(1.0));
    let cube = named(&e, view, "cube_");
    assert_eq!(
        e.get(cube, Node::SCALE).ok(),
        Some(Vector3d {
            x: 1.0,
            y: 1.0,
            z: 1.0
        })
    );
    assert_eq!(e.get(cube, Model::CASTS_SHADOWS).ok(), Some(true));
}

/// The picture of `root`, `w` by `h`, as straight RGBA rows.
fn picture(e: &Engine, root: ObjectId, w: u32, h: u32) -> Vec<u8> {
    let png = ljos::render::Picture::new(w, h)
        .settle(0)
        .png(e, root)
        .expect("drawn");
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a png");
    let mut buf = vec![0; reader.output_buffer_size().expect("sized")];
    reader.next_frame(&mut buf).expect("a frame");
    buf
}

/// The calling test's turn on the GPU, held for the whole test; `None`,
/// said, where there is no adapter. Each test probes with a device of its
/// own and draws on the process's shared one, so tests take turns, as
/// `ljos_render`'s `tests/view3d` do: bringing up wgpu's Vulkan and GL
/// backends on a software driver from several threads at once killed
/// `cargo test` with SIGSEGV on lavapipe and printed nothing. nextest runs
/// each test in a process of its own and never meets it; `cargo test` runs
/// them on threads of one.
pub(crate) fn gpu_turn() -> Option<std::sync::MutexGuard<'static, ()>> {
    let turn = gpu_lock();
    match ljos::item::ljos_3d::offscreen::Offscreen::new() {
        Ok(_) => Some(turn),
        // No adapter is a machine without one; an adapter that gives no
        // device is the renderer's asking gone wrong, and fails (#1476).
        Err(e @ ljos::item::ljos_3d::offscreen::OffscreenError::Adapter(_)) => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// The turn [`gpu_turn`] takes, held whether or not a probe finds an
/// adapter: for a test that draws through the shared device either way.
fn gpu_lock() -> std::sync::MutexGuard<'static, ()> {
    use std::io::Write as _;
    use std::sync::{Mutex, PoisonError};
    static TURN: Mutex<()> = Mutex::new(());
    // A test that failed holding its turn has dropped its devices all the
    // same; the next one may go.
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    // A crash inside the driver prints nothing of its own, and the harness
    // holds back what a test prints until it ends: the last such line
    // names the test a crash was in.
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("a test");
    let _ = writeln!(std::io::stderr(), "ljos_quick3d: {test} takes the device");
    turn
}

fn pixel(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

#[test]
fn a_view_is_drawn_in_the_picture() {
    let (e, root) = load(&format!(
        "Rectangle {{ width: 100; height: 100; color: \"black\"\n{SCENE}\n}}"
    ));
    let Some(_turn) = gpu_turn() else {
        return;
    };
    let rgba = picture(&e, root, 100, 100);
    assert_eq!(pixel(&rgba, 100, 2, 2), [0x1e, 0x1e, 0x1e, 255]);
    assert_eq!(pixel(&rgba, 100, 50, 50), [255, 0, 0, 255]);
}

/// A view that goes lets go of its picture, so a window that makes and
/// drops views over and over keeps one picture, not one for each.
#[test]
fn a_destroyed_view_lets_go_of_its_picture() {
    use ljos_render::{FrameView, RasterConfig, VelloCpuReference};
    let (e, root) = load(
        r##"Item { width: 40; height: 40
               property bool shown: true
               Loader { active: shown; anchors.fill: parent
                        sourceComponent: View3D {
                            PerspectiveCamera { z: 300 }
                            Model { source: "#Cube" } } } }"##,
    );
    let Some(_turn) = gpu_turn() else {
        return;
    };
    let pic = ljos::render::Picture::new(40, 40).settle(0);
    let mut scene = pic.scene(&e, root).expect("laid out");
    let mut r = VelloCpuReference::new(RasterConfig::default());
    let objects = e.object_count();
    for round in 0..20 {
        for shown in [false, true] {
            e.write_by_name(root, "shown", Value::from(shown))
                .expect("shown");
            let out = scene.frame(&e, pic.now());
            r.render(&FrameView::new(&out.snapshot, 1.0))
                .expect("drawn");
            assert_eq!(
                r.view3d_pictures(),
                usize::from(shown),
                "round {round}, shown {shown}"
            );
        }
    }
    assert_eq!(e.object_count(), objects, "the views made are all gone");
}

const M3: &str = r##"
View3D {
    property QtObject env_: env
    width: 100; height: 100
    environment: SceneEnvironment {
        id: env; antialiasingMode: SceneEnvironment.MSAA
    }
    PerspectiveCamera {
        z: 300; fieldOfViewOrientation: PerspectiveCamera.Horizontal
        frustumCullingEnabled: true
    }
    PointLight { linearFade: 2; brightness: 3; ambientColor: "#808080" }
    SpotLight { coneAngle: 50; innerConeAngle: 10; quadraticFade: 0 }
    Model {
        source: "#Sphere"
        materials: PrincipledMaterial {
            baseColor: "red"; metalness: 0.5; roughness: 0.25
            emissiveFactor: Qt.vector3d(0, 1, 0); opacity: 0.5
            alphaMode: PrincipledMaterial.Mask; alphaCutoff: 0.3
            cullMode: Material.NoCulling; lighting: PrincipledMaterial.NoLighting
        }
    }
    Model {
        source: "#Cone"
        materials: DefaultMaterial {
            specularAmount: 0.75; specularRoughness: 0.5
            cullMode: Material.FrontFaceCulling
        }
    }
    Model { source: "#Cylinder" }
}
"##;

#[test]
fn lights_materials_and_cameras_reach_the_scene() {
    use ljos::item::ljos_3d::{AlphaMode, CullMode, Fade, Light, MeshSource, Primitive};
    let (e, view) = load(M3);
    let s = scene::build(&e, view);
    let kinds: Vec<_> = s.walk().iter().map(|(_, n, _)| n.kind.clone()).collect();
    assert_eq!(
        kinds[0],
        NodeKind::Camera(Camera::Perspective {
            fov_degrees: 60.0,
            fov_horizontal: true,
            clip_near: 10.0,
            clip_far: 10000.0,
            frustum_culling: true,
        })
    );
    let NodeKind::Light(Light::Point {
        fade,
        brightness,
        ambient_color,
        ..
    }) = kinds[1]
    else {
        panic!("{:?}", kinds[1]);
    };
    assert_eq!(
        fade,
        Fade {
            constant: 1.0,
            linear: 2.0,
            quadratic: 1.0
        }
    );
    assert_eq!(brightness, 3.0);
    assert!((ambient_color.r - 128.0 / 255.0).abs() < 1e-3);
    let NodeKind::Light(Light::Spot {
        fade,
        cone_angle,
        inner_cone_angle,
        ..
    }) = kinds[2]
    else {
        panic!("{:?}", kinds[2]);
    };
    assert_eq!(
        (fade.quadratic, cone_angle, inner_cone_angle),
        (0.0, 50.0, 10.0)
    );

    let NodeKind::Model(sphere) = &kinds[3] else {
        panic!("{:?}", kinds[3]);
    };
    assert_eq!(sphere.mesh, MeshSource::Primitive(Primitive::Sphere));
    let Material::Principled(p) = &sphere.material else {
        panic!("{:?}", sphere.material);
    };
    assert_eq!((p.base_color.r, p.base_color.g), (1.0, 0.0));
    assert_eq!((p.metalness, p.roughness, p.opacity), (0.5, 0.25, 0.5));
    assert_eq!(p.emissive, [0.0, 1.0, 0.0]);
    assert_eq!((p.alpha_mode, p.alpha_cutoff), (AlphaMode::Mask, 0.3));
    assert_eq!((p.cull_mode, p.lighting), (CullMode::None, Lighting::None));

    let NodeKind::Model(cone) = &kinds[4] else {
        panic!("{:?}", kinds[4]);
    };
    assert_eq!(cone.mesh, MeshSource::Primitive(Primitive::Cone));
    let Material::Default(d) = &cone.material else {
        panic!("{:?}", cone.material);
    };
    assert_eq!((d.specular_amount, d.specular_roughness), (0.75, 0.5));
    assert_eq!(d.cull_mode, CullMode::Front);
    assert!(matches!(&kinds[5], NodeKind::Model(m)
        if m.mesh == MeshSource::Primitive(Primitive::Cylinder)));

    // High, the default quality, is 4 samples; Medium 2, VeryHigh 8.
    assert_eq!(s.environment().msaa_samples, 4);
    let env = named(&e, view, "env_");
    for (quality, samples) in [(0, 2), (2, 8)] {
        e.write_by_name(env, "antialiasingQuality", Value::from(quality))
            .expect("quality");
        assert_eq!(scene::build(&e, view).environment().msaa_samples, samples);
    }
    e.write_by_name(env, "antialiasingMode", Value::from(0))
        .expect("mode");
    assert_eq!(scene::build(&e, view).environment().msaa_samples, 1);
}

#[test]
fn the_new_types_start_from_the_documented_values() {
    let (e, root) = load(
        r##"View3D {
               property QtObject point_: point
               property QtObject spot_: spot
               property QtObject pbr_: pbr
               property QtObject plain_: plain
               property QtObject env_: env
               property QtObject camera_: camera
               environment: SceneEnvironment { id: env }
               PerspectiveCamera { id: camera }
               PointLight { id: point }
               SpotLight { id: spot }
               PrincipledMaterial { id: pbr }
               DefaultMaterial { id: plain } }"##,
    );
    let point = named(&e, root, "point_");
    assert_eq!(e.get(point, PointLight::CONSTANT_FADE).ok(), Some(1.0));
    assert_eq!(e.get(point, PointLight::LINEAR_FADE).ok(), Some(0.0));
    assert_eq!(e.get(point, PointLight::QUADRATIC_FADE).ok(), Some(1.0));
    let spot = named(&e, root, "spot_");
    assert_eq!(e.get(spot, SpotLight::CONE_ANGLE).ok(), Some(40.0));
    assert_eq!(e.get(spot, SpotLight::INNER_CONE_ANGLE).ok(), Some(30.0));
    assert_eq!(e.get(spot, SpotLight::QUADRATIC_FADE).ok(), Some(1.0));
    let pbr = named(&e, root, "pbr_");
    assert_eq!(e.get(pbr, PrincipledMaterial::METALNESS).ok(), Some(0.0));
    assert_eq!(e.get(pbr, PrincipledMaterial::ROUGHNESS).ok(), Some(0.0));
    assert_eq!(e.get(pbr, PrincipledMaterial::ALPHA_CUTOFF).ok(), Some(0.5));
    assert_eq!(e.get(pbr, crate::Material::CULL_MODE).ok(), Some(0));
    let plain = named(&e, root, "plain_");
    assert_eq!(
        e.get(plain, DefaultMaterial::SPECULAR_AMOUNT).ok(),
        Some(0.0)
    );
    let env = named(&e, root, "env_");
    assert_eq!(
        e.get(env, SceneEnvironment::ANTIALIASING_QUALITY).ok(),
        Some(1)
    );
    let camera = named(&e, root, "camera_");
    assert_eq!(
        e.get(camera, crate::Camera::FRUSTUM_CULLING_ENABLED).ok(),
        Some(false)
    );
}

/// What an application writes: a geometry type of its own, a square of
/// `size` facing +Z, as a fan.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Square", extends = Geometry)]
struct Square {
    #[ljos(base)]
    geometry: Geometry,
}

impl Square {
    fn fill(e: &Engine, me: ObjectId, size: f32) {
        let h = size / 2.0;
        e.with_mut(me, |s: &mut Square| {
            let g = &mut s.geometry;
            g.clear();
            g.set_vertex_data(
                [-h, -h, 0.0, h, -h, 0.0, h, h, 0.0, -h, h, 0.0]
                    .iter()
                    .flat_map(|f: &f32| f.to_le_bytes())
                    .collect(),
            );
            g.set_stride(12);
            g.add_attribute(Semantic::Position, 0, ComponentType::F32);
            g.set_primitive_type(PrimitiveType::TriangleFan);
        })
        .expect("filled");
        Geometry::update(e, me);
    }
}

fn load_square(qml: &str) -> (Engine, ObjectId) {
    let e = ljos::engine();
    register(&e);
    e.register_module(ljos::module!("Test" 1.0 => [Square]));
    let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
    project.add(
        "Main",
        format!("import QtQuick\nimport QtQuick3D\nimport Test\n{qml}\n"),
    );
    let compiled = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .expect("created");
    (e, root)
}

const SQUARE: &str = r##"
Rectangle {
    property QtObject square_: square
    width: 100; height: 100; color: "black"
    View3D {
        anchors.fill: parent
        environment: SceneEnvironment {
            clearColor: "#202020"; backgroundMode: SceneEnvironment.Color
        }
        OrthographicCamera { z: 300 }
        Model {
            geometry: Square { id: square }
            materials: DefaultMaterial {
                lighting: DefaultMaterial.NoLighting; diffuseColor: "red"
            }
        }
    }
}
"##;

fn view_of(e: &Engine, root: ObjectId) -> ObjectId {
    e.children(root)
        .into_iter()
        .find(|c| e.is::<View3D>(*c))
        .expect("a view")
}

#[test]
fn a_geometry_reaches_the_scene_once_it_is_updated() {
    use ljos::item::ljos_3d::MeshSource;
    let (e, root) = load_square(SQUARE);
    let view = view_of(&e, root);
    let square = named(&e, root, "square_");
    let model_mesh = |s: &ljos::item::ljos_3d::Scene| {
        s.walk().iter().find_map(|(_, n, _)| match &n.kind {
            NodeKind::Model(m) => Some(m.mesh.clone()),
            _ => None,
        })
    };
    assert_eq!(
        model_mesh(&scene::build(&e, view)),
        None,
        "nothing committed yet: the model is a plain node"
    );

    Square::fill(&e, square, 60.0);
    let a = scene::build(&e, view);
    let Some(MeshSource::Custom(first)) = model_mesh(&a) else {
        panic!("{:?}", model_mesh(&a));
    };
    assert_eq!(first.vertex_data().len(), 48);
    assert!(a.same_as(&scene::build(&e, view)), "no update, no change");

    Square::fill(&e, square, 80.0);
    let b = scene::build(&e, view);
    assert!(!a.same_as(&b));
    let Some(MeshSource::Custom(second)) = model_mesh(&b) else {
        panic!();
    };
    assert_eq!(second.id(), first.id(), "the same geometry, revised");
    assert_ne!(second.revision(), first.revision());
}

#[test]
fn a_view_is_drawn_again_when_its_geometry_is_updated() {
    use ljos_render::{FrameView, RasterConfig, VelloCpuReference};
    let Some(_turn) = gpu_turn() else {
        return;
    };
    let (e, root) = load_square(SQUARE);
    let square = named(&e, root, "square_");
    Square::fill(&e, square, 30.0);
    let pic = ljos::render::Picture::new(100, 100).settle(0);
    let mut scene = pic.scene(&e, root).expect("laid out");
    let mut r = VelloCpuReference::new(RasterConfig::default());
    let first = scene.frame(&e, pic.now());
    assert!(
        !scene.frame(&e, pic.now()).changed,
        "a still geometry costs nothing"
    );
    r.render(&FrameView::new(&first.snapshot, 1.0))
        .expect("drawn");

    Square::fill(&e, square, 80.0);
    let second = scene.frame(&e, pic.now());
    assert!(second.changed, "update() dirtied the view");
    r.render(&FrameView::new(&second.snapshot, 1.0))
        .expect("drawn");
    assert_eq!(r.view3d_pictures(), 1);

    let rgba = picture(&e, root, 100, 100);
    assert_eq!(pixel(&rgba, 100, 50, 50), [255, 0, 0, 255]);
    assert_eq!(
        pixel(&rgba, 100, 20, 50),
        [255, 0, 0, 255],
        "the larger one"
    );
    assert_eq!(pixel(&rgba, 100, 5, 50), [0x1e, 0x1e, 0x1e, 255]);
}

const SHADOWS: &str = r##"
View3D {
    width: 100; height: 100
    PerspectiveCamera { z: 300 }
    DirectionalLight { castsShadow: false }
    DirectionalLight {
        castsShadow: true; shadowFactor: 50; shadowBias: 4; shadowMapFar: 800
        shadowMapQuality: Light.ShadowMapQualityHigh
        softShadowQuality: Light.PCF64; pcfFactor: 3
        csmNumSplits: 2; csmSplit1: 0.2; csmBlendRatio: 0.1; lockShadowmapTexels: true
    }
    SpotLight { castsShadow: true; softShadowQuality: Light.Hard }
    Model { source: "#Cube"; castsShadows: false; receivesShadows: false }
    Model { source: "#Cube" }
}
"##;

#[test]
fn shadow_properties_reach_the_scene() {
    use ljos::item::ljos_3d::{Cascades, Shadow};
    let (e, view) = load(SHADOWS);
    let s = scene::build(&e, view);
    let nodes: Vec<_> = s.walk().iter().map(|(_, n, _)| (*n).clone()).collect();
    assert_eq!(nodes[1].shadow, None, "a light that casts none");
    assert_eq!(
        nodes[2].shadow,
        Some(Shadow {
            map_size: 1024,
            bias: 4.0,
            factor: 0.5,
            far: 800.0,
            samples: 16,
            pcf_radius: 3.0,
            cascades: Cascades {
                splits: 2,
                at: [0.2, 0.25, 0.5],
                blend: 0.1,
                lock_texels: true,
            },
        })
    );
    let spot = nodes[3].shadow.as_ref().expect("the spot light casts");
    assert_eq!((spot.samples, spot.map_size), (1, 256));
    assert_eq!(spot.cascades, Cascades::default());
    assert!(!nodes[4].casts_shadows && !nodes[4].receives_shadows);
    assert!(nodes[5].casts_shadows && nodes[5].receives_shadows);
}

#[test]
fn the_shadow_properties_start_from_the_documented_values() {
    let (e, view) = load("View3D { property QtObject sun_: sun\nDirectionalLight { id: sun } }");
    let sun = named(&e, view, "sun_");
    assert_eq!(e.get(sun, Light::CASTS_SHADOW).ok(), Some(false));
    assert_eq!(e.get(sun, Light::SHADOW_FACTOR).ok(), Some(75.0));
    assert_eq!(e.get(sun, Light::SHADOW_BIAS).ok(), Some(10.0));
    assert_eq!(e.get(sun, Light::SHADOW_MAP_FAR).ok(), Some(5000.0));
    assert_eq!(e.get(sun, Light::PCF_FACTOR).ok(), Some(2.0));
    assert_eq!(e.get(sun, Light::SHADOW_MAP_QUALITY).ok(), Some(0));
    assert_eq!(e.get(sun, Light::SOFT_SHADOW_QUALITY).ok(), Some(1));
    assert_eq!(e.get(sun, DirectionalLight::CSM_NUM_SPLITS).ok(), Some(0));
    assert_eq!(e.get(sun, DirectionalLight::CSM_SPLIT2).ok(), Some(0.25));
    assert_eq!(
        e.get(sun, DirectionalLight::CSM_BLEND_RATIO).ok(),
        Some(0.05)
    );
}

// A string is not a uniform: a snippet has no string type to read it as.
#[test]
fn a_custom_material_s_own_properties_are_its_uniforms() {
    let (e, view) = load(
        r##"
View3D {
    property QtObject m_: m
    Model { source: "#Rectangle"
        materials: CustomMaterial { id: m
            property color tint: "red"; property real level: 0.5; property string note: ""
            property TextureInput picture: TextureInput {}
        }
    }
}
"##,
    );
    let m = named(&e, view, "m_");
    assert_eq!(e.read_by_name(m, "shadingMode").to_number(), 1.0);
    let names: Vec<String> = custom::inputs(&e, m, CustomMaterial::PROPERTY_COUNT)
        .iter()
        .map(|i| match i {
            custom::Input::Uniform(n, ..)
            | custom::Input::Matrix(n, _)
            | custom::Input::Texture(n, _) => n.clone(),
        })
        .collect();
    assert_eq!(names, ["tint", "level", "picture"]);
}

// A map's every tile is a CustomMaterial of the same two files
// (osmbuildings): one program serves them all, translated once and
// compiled on the device once, whatever each tile's values.
#[test]
fn custom_materials_of_the_same_snippets_draw_with_one_program() {
    let (e, view) = load(
        r##"
View3D {
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded; property real level: 0.5
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = vec4(level); }" } }
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded; property real level: 0.25
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = vec4(level); }" } }
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded; property real level: 0.5
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = vec4(level, 0.0, 0.0, 1.0); }" } }
    Model { source: "#Cube"
        materials: CustomMaterial { property real level: 0.5
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = vec4(level); }" } }
}
"##,
    );
    let before = translated();
    let built = scene::build(&e, view);
    let programs: Vec<_> = built
        .walk()
        .iter()
        .filter_map(|(_, n, _)| match &n.kind {
            NodeKind::Model(m) => match &m.material {
                Material::Custom(c) => Some(c.program.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(programs.len(), 4, "every model draws");
    let same = |a: usize, b: usize| std::sync::Arc::ptr_eq(&programs[a], &programs[b]);
    assert!(same(0, 1), "the same snippets share their program");
    assert!(!same(0, 2), "other code is another program");
    assert!(!same(0, 3), "a shaded material is another program");
    assert_eq!(
        translated() - before,
        3,
        "each program's snippets are translated once"
    );
}

/// The programs made of snippets' text on this thread so far.
fn translated() -> usize {
    custom::counts::TRANSLATED.with(std::cell::Cell::get)
}

// A map's tiles of one broken file warn once, as one program of it would,
// not once a tile.
#[test]
fn custom_materials_of_the_same_broken_snippets_are_tried_and_warned_of_once() {
    let (e, view) = load(
        r##"
View3D {
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = texture(missingTexture, vec2(0.5)); }" } }
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = texture(missingTexture, vec2(0.5)); }" } }
}
"##,
    );
    let before = translated();
    let built = scene::build(&e, view);
    assert_eq!(translated() - before, 1, "the text is translated once");
    let warnings = e.take_warnings();
    assert_eq!(
        warnings
            .iter()
            .filter(|w| w.contains("missingTexture"))
            .count(),
        1,
        "and warned of once: {warnings:?}"
    );
    assert!(
        !built
            .walk()
            .iter()
            .any(|(_, n, _)| matches!(n.kind, NodeKind::Model(_))),
        "neither model draws"
    );
}

// The failure is the thread's, but each engine has its warnings: a
// second engine loading the same broken text while the first still holds
// it is told of it too, though it is not translated again.
#[test]
fn a_second_engine_is_warned_of_broken_snippets_the_first_holds() {
    let qml = r##"
View3D {
    Model { source: "#Cube"
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = texture(otherTexture, vec2(0.5)); }" } }
}
"##;
    let warned = |e: &Engine| {
        e.take_warnings()
            .iter()
            .filter(|w| w.contains("otherTexture"))
            .count()
    };
    let before = translated();
    let (a, a_view) = load(qml);
    let _a = scene::build(&a, a_view);
    assert_eq!(warned(&a), 1, "the first engine is told");
    let (b, b_view) = load(qml);
    let _b = scene::build(&b, b_view);
    assert_eq!(warned(&b), 1, "and so is the second");
    assert_eq!(translated() - before, 1, "which translates nothing again");
}

// Qt makes a material's shaders when it first draws them: the hidden
// studio floor of fx-material-showroom, whose snippet samples a texture
// its material never declares, warns of nothing until it is shown.
#[test]
fn a_hidden_model_s_custom_material_is_made_once_it_is_shown() {
    let (e, view) = load(
        r##"
View3D {
    property QtObject floor_: floor
    Model { id: floor; source: "#Rectangle"; visible: false
        materials: CustomMaterial { shadingMode: CustomMaterial.Unshaded
            __fragmentShaderCode: "void MAIN() { FRAGCOLOR = texture(paramsTexture, vec2(0.5)); }" } }
}
"##,
    );
    let before = translated();
    let translated = || translated() - before;
    let warned = |e: &Engine| {
        e.take_warnings()
            .iter()
            .any(|w| w.contains("paramsTexture"))
    };
    let _ = scene::build(&e, view);
    assert_eq!(translated(), 0, "a hidden model's snippets wait");
    assert!(!warned(&e), "nothing is warned of while it is hidden");
    e.write_by_name(named(&e, view, "floor_"), "visible", Value::from(true))
        .expect("shown");
    let built = scene::build(&e, view);
    assert_eq!(translated(), 1, "shown, its snippets are translated");
    assert!(warned(&e), "and what they lack is warned of");
    assert!(
        !built
            .walk()
            .iter()
            .any(|(_, n, _)| matches!(n.kind, NodeKind::Model(_))),
        "snippets that make no program leave the model out"
    );
    for visible in [false, true] {
        e.write_by_name(named(&e, view, "floor_"), "visible", Value::from(visible))
            .expect("hidden and shown again");
        let _ = scene::build(&e, view);
    }
    assert_eq!(translated(), 1, "shown again, nothing is translated again");
    assert!(!warned(&e), "nor warned of again");
}

/// The mapping read through a name-keyed graph, as the web holds its
/// objects, builds the scene the engine builds from the same QML.
mod same_mapping {
    use ljos::item::ljos_3d::math::Vec3;
    use ljos::item::ljos_3d::qml::{self, MapGraph, MapValue as V, Type3d as T, enums, srgb8};

    use super::*;

    fn rgb(r: u8, g: u8, b: u8) -> V {
        V::Color(srgb8([r, g, b, 255]))
    }

    /// Each object of the graph is the scene node the engine's object of
    /// the same name became, and the two scenes draw the same.
    fn assert_same(e: &Engine, view: ObjectId, g: &MapGraph, gv: usize, pairs: &[(&str, usize)]) {
        let native = scene::build_with_ids(e, view);
        let web = qml::build(g, gv);
        for &(name, o) in pairs {
            assert_eq!(
                native.ids.get(&named(e, view, name)),
                web.ids.get(&o),
                "{name} is another node"
            );
        }
        assert!(
            native.scene.same_as(&web.scene),
            "engine {:#?}\nweb {:#?}",
            native.scene,
            web.scene
        );
    }

    #[test]
    fn a_lit_cube_from_a_name_keyed_graph_is_the_engines_scene() {
        let (e, view) = load(
            r##"
View3D {
    property QtObject camera_: camera
    property QtObject sun_: sun
    property QtObject cube_: cube
    width: 100; height: 100
    camera: camera
    environment: SceneEnvironment {
        clearColor: "#202020"; backgroundMode: SceneEnvironment.Color
        antialiasingMode: SceneEnvironment.MSAA
    }
    PerspectiveCamera { id: camera; z: 300; fieldOfView: 45 }
    DirectionalLight {
        id: sun; eulerRotation.x: -30; brightness: 2; color: "#ffeecc"
        castsShadow: true; shadowMapQuality: Light.ShadowMapQualityHigh
    }
    Model {
        id: cube; source: "#Cube"
        position: Qt.vector3d(10, 20, 0); eulerRotation.y: 45; scale: Qt.vector3d(2, 2, 2)
        materials: PrincipledMaterial { baseColor: "#ff8000"; metalness: 0.5; roughness: 0.25 }
    }
}
"##,
        );
        let mut g = MapGraph::new();
        let gv = g.add(T::View3D);
        let env = g.add(T::SceneEnvironment);
        g.set(env, "clearColor", rgb(0x20, 0x20, 0x20))
            .set(
                env,
                "backgroundMode",
                V::Number(f64::from(enums::background::COLOR)),
            )
            .set(
                env,
                "antialiasingMode",
                V::Number(f64::from(enums::antialiasing::MSAA)),
            );
        let camera = g.add(T::PerspectiveCamera);
        g.set(camera, "z", V::Number(300.0))
            .set(camera, "fieldOfView", V::Number(45.0));
        let sun = g.add(T::DirectionalLight);
        g.set(
            sun,
            "eulerRotation",
            V::Vector3d(Vec3::new(-30.0, 0.0, 0.0)),
        )
        .set(sun, "brightness", V::Number(2.0))
        .set(sun, "color", rgb(0xff, 0xee, 0xcc))
        .set(sun, "castsShadow", V::Bool(true))
        .set(
            sun,
            "shadowMapQuality",
            V::Number(f64::from(enums::shadow_map::HIGH)),
        );
        let cube = g.add(T::Model);
        let paint = g.add(T::PrincipledMaterial);
        g.set(cube, "source", V::Url("#Cube".into()))
            .set(cube, "position", V::Vector3d(Vec3::new(10.0, 20.0, 0.0)))
            .set(
                cube,
                "eulerRotation",
                V::Vector3d(Vec3::new(0.0, 45.0, 0.0)),
            )
            .set(cube, "scale", V::Vector3d(Vec3::new(2.0, 2.0, 2.0)))
            .set(cube, "materials", V::Objects(vec![paint]))
            .set(paint, "baseColor", rgb(0xff, 0x80, 0x00))
            .set(paint, "metalness", V::Number(0.5))
            .set(paint, "roughness", V::Number(0.25));
        g.set(gv, "environment", V::Object(env))
            .set(gv, "camera", V::Object(camera))
            .append(gv, camera)
            .append(gv, sun)
            .append(gv, cube);
        assert_same(
            &e,
            view,
            &g,
            gv,
            &[("camera_", camera), ("sun_", sun), ("cube_", cube)],
        );
        // The comparison sees a member's difference.
        g.set(paint, "metalness", V::Number(0.6));
        let web = qml::build(&g, gv);
        assert!(!scene::build(&e, view).same_as(&web.scene));
    }

    // Every member left out on both sides: the graph's `None` takes the
    // mapping's default, the engine's member holds its type's `Default`.
    // One scene means the two are written once and agree.
    #[test]
    fn a_member_the_graph_leaves_out_draws_as_the_engines_default() {
        let (e, view) = load(
            r##"
import QtQuick3D.Helpers
View3D {
    property QtObject ortho_: ortho
    property QtObject point_: point
    property QtObject spot_: spot
    property QtObject plain_: plain
    property QtObject shiny_: shiny
    environment: ExtendedSceneEnvironment {}
    OrthographicCamera { id: ortho }
    PointLight { id: point; castsShadow: true }
    SpotLight { id: spot }
    Model { id: plain; source: "#Sphere"; materials: DefaultMaterial {} }
    Model { id: shiny; source: "#Cone"; materials: PrincipledMaterial {} }
}
"##,
        );
        let mut g = MapGraph::new();
        let gv = g.add(T::View3D);
        let env = g.add(T::ExtendedSceneEnvironment);
        let ortho = g.add(T::OrthographicCamera);
        let point = g.add(T::PointLight);
        g.set(point, "castsShadow", V::Bool(true));
        let spot = g.add(T::SpotLight);
        let plain = g.add(T::Model);
        let dm = g.add(T::DefaultMaterial);
        g.set(plain, "source", V::Url("#Sphere".into())).set(
            plain,
            "materials",
            V::Objects(vec![dm]),
        );
        let shiny = g.add(T::Model);
        let pm = g.add(T::PrincipledMaterial);
        g.set(shiny, "source", V::Url("#Cone".into())).set(
            shiny,
            "materials",
            V::Objects(vec![pm]),
        );
        g.set(gv, "environment", V::Object(env));
        for o in [ortho, point, spot, plain, shiny] {
            g.append(gv, o);
        }
        assert_same(
            &e,
            view,
            &g,
            gv,
            &[
                ("ortho_", ortho),
                ("point_", point),
                ("spot_", spot),
                ("plain_", plain),
                ("shiny_", shiny),
            ],
        );
    }

    #[test]
    fn an_enumeration_by_name_maps_as_the_graphs_number() {
        let (e, view) = load(
            r##"
View3D {
    property QtObject cube_: cube
    environment: SceneEnvironment { tonemapMode: SceneEnvironment.TonemapModeAces }
    Model {
        id: cube; source: "#Cube"
        materials: PrincipledMaterial {
            lighting: PrincipledMaterial.NoLighting; cullMode: Material.FrontFaceCulling
            alphaMode: PrincipledMaterial.Blend; metalnessChannel: Material.R
        }
    }
}
"##,
        );
        let n = |v: i32| V::Number(f64::from(v));
        let mut g = MapGraph::new();
        let gv = g.add(T::View3D);
        let env = g.add(T::SceneEnvironment);
        g.set(env, "tonemapMode", n(enums::tonemap::ACES));
        let cube = g.add(T::Model);
        let pm = g.add(T::PrincipledMaterial);
        g.set(cube, "source", V::Url("#Cube".into()))
            .set(cube, "materials", V::Objects(vec![pm]))
            .set(pm, "lighting", n(enums::lighting::NO_LIGHTING))
            .set(pm, "cullMode", n(enums::cull::FRONT))
            .set(pm, "alphaMode", n(enums::alpha::BLEND))
            .set(pm, "metalnessChannel", n(enums::channel::R));
        g.set(gv, "environment", V::Object(env)).append(gv, cube);
        assert_same(&e, view, &g, gv, &[("cube_", cube)]);
    }
}

/// What an application writes: texture data of its own, filled from Rust.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Pixels", extends = TextureData)]
struct Pixels {
    #[ljos(base)]
    data: TextureData,
}

#[test]
fn texture_data_reaches_a_texture_once_it_is_updated() {
    let e = ljos::engine();
    register(&e);
    e.register_module(ljos::module!("Test" 1.0 => [Pixels]));
    let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
    project.add(
        "Main",
        "import QtQuick\nimport QtQuick3D\nimport Test\nView3D {\n\
         property QtObject tex_: tex\nproperty QtObject data_: data\n\
         width: 10; height: 10\n\
         Texture { id: tex; source: \"missing.png\"; textureData: Pixels { id: data } }\n}\n",
    );
    let compiled = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    let view = e
        .create_from_url("Main", None, Vec::new())
        .expect("created");
    let (tex, data) = (named(&e, view, "tex_"), named(&e, view, "data_"));
    assert!(
        texture::image_of(&e, view, tex).is_none(),
        "nothing committed yet"
    );

    e.with_mut(data, |p: &mut Pixels| {
        p.data.set_size(2, 1);
        p.data
            .set_format(ljos::item::ljos_3d::texture_data::format::RGBA8);
        p.data
            .set_texture_data(vec![255, 0, 0, 255, 0, 255, 0, 255]);
    })
    .expect("filled");
    TextureData::update(&e, data);
    let first = texture::image_of(&e, view, tex).expect("committed");
    assert_eq!(first.size(), [2, 1]);
    first.with_pixels(&mut |p| assert_eq!(p, [255, 0, 0, 255, 0, 255, 0, 255]));

    TextureData::update(&e, data);
    let second = texture::image_of(&e, view, tex).expect("committed again");
    assert_ne!(
        first.id(),
        second.id(),
        "a revision is new pixels to upload"
    );
}

/// Every Model naming one file draws the one mesh, so the renderer, which
/// uploads by geometry, uploads it once.
#[test]
fn models_naming_one_file_share_its_meshes() {
    use ljos::item::ljos_3d::MeshSource;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/quick3d/models/two-squares.mesh"
    );
    let (e, root) = load(&format!(
        r##"View3D {{ width: 40; height: 40
               OrthographicCamera {{ z: 300 }}
               Model {{ source: "file://{path}" }}
               Model {{ source: "file://{path}"; x: 10 }} }}"##
    ));
    // The scene is what is checked, so the test runs without an adapter
    // too; drawing it still goes through the process's shared device, so
    // the turn is held even where a probe finds no adapter.
    let _turn = gpu_lock();
    let _ = ljos::render::Picture::new(40, 40).settle(0).png(&e, root);
    let scene = scene::build(&e, root);
    let mut ids: Vec<_> = scene
        .walk()
        .iter()
        .filter_map(|(_, n, _)| match &n.kind {
            NodeKind::Model(m) => match &m.mesh {
                MeshSource::Custom(g) => Some(g.id()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 4, "two sub-meshes on each of two Models");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 2, "one geometry for each sub-mesh of the file");
}

#[test]
fn a_destroyed_particle_system_lets_go_of_what_is_bound_to_its_time() {
    let e = ljos::engine();
    register(&e);
    // Its clock runs on the picture's.
    let pic = ljos::render::Picture::new(40, 40).settle(300);
    pic.install(&e);
    let mut project = ljos_compiler::Project::new(ljos::dev::EngineOracle::from_engine(&e));
    project.add(
        "Main",
        r#"import QtQuick
import QtQuick3D
import QtQuick3D.Particles3D
Item {
    width: 40; height: 40
    property QtObject system_: system
    property real twice: system ? system.time * 2 : -1
    View3D {
        anchors.fill: parent
        Node {
            visible: false
            ParticleSystem3D { id: system }
        }
    }
}
"#,
    );
    let compiled = ljos_compiler::compile_file(&project, "Main").expect("compiles");
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .expect("created");
    // Read once, the binding reads the time; nothing shows it.
    let _ = e.read_by_name(root, "twice");
    let _scene = pic.scene(&e, root).expect("laid out");
    let twice = e.property_index(root, "twice").expect("twice");
    assert!(
        e.is_made_on_read(root, twice),
        "the hidden system keeps what only a binding of the root reads of its time"
    );

    let system = named(&e, root, "system_");
    assert!(e.destroy(system));
    e.process_deferred_deletes();
    assert!(!e.is_alive(system));
    assert!(
        !e.is_made_on_read(root, twice),
        "gone, the system keeps nothing"
    );
}

/// Writes a `side` by `side` PNG of one colour at `path`.
fn face_file(path: &std::path::Path, side: u32, rgb: [u8; 3]) {
    let file = std::fs::File::create(path).expect("created");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), side, side);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let pixels: Vec<u8> = (0..side * side).flat_map(|_| rgb).collect();
    encoder
        .write_header()
        .expect("header")
        .write_image_data(&pixels)
        .expect("written");
}

#[test]
fn a_cube_map_of_six_faces_reaches_the_scene_as_a_baked_cube() {
    let dir = std::env::temp_dir().join(format!("ljos-cube-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    for (i, p) in ["posx", "negx", "posy", "negy", "posz", "negz"]
        .iter()
        .enumerate()
    {
        face_file(&dir.join(format!("sky_{p}.png")), 4, [i as u8 * 40, 0, 0]);
    }
    let (e, view) = load(&format!(
        r##"View3D {{ width: 40; height: 40
               environment: SceneEnvironment {{
                   backgroundMode: SceneEnvironment.SkyBoxCubeMap
                   skyBoxCubeMap: CubeMapTexture {{ source: "file://{}/sky_%p.png" }}
               }}
               PerspectiveCamera {{ }} }}"##,
        dir.display()
    ));
    // The scene is wired up with no GPU at all; only the picture needs one.
    let scene = scene::build(&e, view);
    let warnings = e.take_warnings();
    let env = scene.environment();
    assert_eq!(env.background, Background::SkyBoxCubeMap, "{warnings:?}");
    let cube = env.sky_box_cube_map.as_ref().expect("a cube");
    assert_eq!(cube.image.baked().map(|b| b.across), Some(4));
    let Some(_turn) = gpu_turn() else {
        return;
    };
    // The faces come in over a few frames.
    for _ in 0..5 {
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    let rgba = picture(&e, view, 40, 40);
    // The camera looks down -Z, at the last face.
    let centre = pixel(&rgba, 40, 20, 20);
    assert!(
        centre[0] > 150 && centre[1] < 30 && centre[2] < 30,
        "{centre:?}"
    );
}

const NODES: &str = r"
Item {
    property QtObject outer_: outer
    property QtObject inner_: inner
    property QtObject a_: a
    property QtObject b_: b
    Node {
        id: outer
        Node { id: inner }
        Node { id: a }
        Node { id: b; Item { width: 5 } }
    }
}
";

fn data_of(e: &Engine, o: ObjectId) -> Vec<ObjectId> {
    match e.read(o, Object3D::DATA.index) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        other => panic!("data is {other:?}"),
    }
}

/// A node put in another's `data` moves there, so that two put in each
/// other make no ring for a walk of the lists to go round (#1675).
#[test]
fn a_node_put_in_the_data_of_one_it_holds_stays_where_it_was() {
    let (e, root) = load(NODES);
    let [outer, inner, a, b] = ["outer_", "inner_", "a_", "b_"].map(|n| named(&e, root, n));
    let data = Object3D::DATA.index;
    let parent = |o: ObjectId| e.read_by_name(o, "parent").as_object();
    let item = data_of(&e, b)[0];

    e.list_append(a, data, b).unwrap();
    assert_eq!((data_of(&e, outer), parent(b)), (vec![inner, a], Some(a)));
    e.list_append(a, data, b).unwrap();
    assert_eq!(data_of(&e, a), [b], "there already");
    for (to, node) in [(b, a), (a, a), (inner, outer)] {
        let got = e.list_append(to, data, node);
        assert!(matches!(got, Err(EngineError::InsideItself)), "{got:?}");
    }
    assert_eq!((data_of(&e, b), parent(a)), (vec![item], Some(outer)));

    // Taken out it is in nothing, and may hold what held it.
    e.list_assign(a, data, &Value::list(Vec::new())).unwrap();
    assert_eq!((data_of(&e, a), parent(b)), (vec![], None));
    e.list_append(b, data, a).unwrap();
    assert_eq!((data_of(&e, b), parent(a)), (vec![item, a], Some(b)));
    e.list_truncate(b, data, 0).unwrap();
    assert_eq!(e.read_by_name(item, "parent"), Value::Null);
}

/// The same before the nodes are completed, when what holds them is what
/// they were put in.
#[test]
fn nodes_put_in_each_other_before_they_complete_make_no_ring() {
    let (e, _) = load(NODES);
    let data = Object3D::DATA.index;
    let [a, b, c] = [(); 3].map(|()| e.create_native_incomplete(Node::default(), None).unwrap());
    e.list_append(a, data, b).unwrap();
    for (to, node) in [(b, a), (a, a)] {
        assert!(e.list_append(to, data, node).is_err());
    }
    e.list_append(b, data, c).unwrap();
    e.list_append(a, data, c).unwrap();
    assert_eq!((data_of(&e, a), data_of(&e, b)), (vec![b, c], vec![]));
    for o in [c, b, a] {
        e.complete(o).unwrap();
    }
    for o in [b, c] {
        assert_eq!(e.read_by_name(o, "parent").as_object(), Some(a));
    }
}
