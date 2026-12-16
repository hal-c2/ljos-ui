//! `BakedLightmap` and `Lightmapper` in QML: the file a scene draws its
//! baked light from, and the bake an application is started to do.

use std::path::{Path, PathBuf};

use ljos::item::ljos_3d::lightmap::{self, Entry, Lightmaps};
use ljos::item::ljos_3d::mesh::Mesh;
use ljos::item::ljos_3d::{BakeMode, MeshSource, NodeKind, Primitive};
use ljos::prelude::*;

use crate::scene;

fn load(qml: &str, arguments: &[&str]) -> (Engine, ObjectId) {
    let e = ljos::engine();
    crate::register(&e);
    // Before the root, as the host gives them.
    if let Ok(app) = e.singleton::<Application>() {
        let list = arguments.iter().map(|a| Value::from(*a)).collect();
        e.write_internal(
            app,
            Application::ARGUMENTS.index,
            Value::list(list),
            ljos::ljos_engine::WriteKind::Imperative,
        )
        .expect("arguments");
    }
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

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ljos-lightmap-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

/// A file with the map `key`: a rectangle, a 2 by 2 map of grey.
fn lightmap_file(path: &Path, key: &str) {
    let mut mesh = Mesh::primitive(Primitive::Rectangle);
    mesh.lightmap_uvs = mesh
        .positions
        .iter()
        .map(|p| [p[0] + 0.5, p[1] + 0.5])
        .collect();
    let maps = Lightmaps {
        entries: vec![Entry {
            key: key.into(),
            mesh,
            width: 2,
            height: 2,
            texels: vec![[0.25, 0.25, 0.25, 1.0]; 4],
            parts: Vec::new(),
        }],
    };
    std::fs::write(path, lightmap::write(&maps)).expect("written");
}

fn scene_qml(file: &Path, key: &str) -> String {
    format!(
        r##"View3D {{ width: 40; height: 40
               environment: SceneEnvironment {{
                   lightmapper: Lightmapper {{
                       source: "file://{}"; samples: 4; bounces: 1; texelsPerUnit: 0.5
                       denoiseSigma: 0
                   }}
               }}
               OrthographicCamera {{ z: 300 }}
               DirectionalLight {{ bakeMode: Light.BakeModeAll }}
               Model {{
                   source: "#Rectangle"; scale: Qt.vector3d(0.2, 0.2, 1)
                   usedInBakedLighting: true
                   bakedLightmap: BakedLightmap {{ key: "{key}" }}
                   materials: DefaultMaterial {{ }}
               }} }}"##,
        file.display()
    )
}

/// The model of the scene, and whether it carries a map.
fn the_model(e: &Engine, view: ObjectId) -> (MeshSource, bool) {
    let scene = scene::build(e, view);
    scene
        .walk()
        .iter()
        .find_map(|(_, n, _)| match &n.kind {
            NodeKind::Model(m) => Some((
                m.mesh.clone(),
                n.baked.as_ref().is_some_and(|b| b.lightmap.is_some()),
            )),
            _ => None,
        })
        .expect("a model")
}

#[test]
fn a_keyed_model_is_drawn_from_the_lightmap_file() {
    let dir = dir("read");
    let file = dir.join("lightmaps.bin");
    lightmap_file(&file, "wall");
    let (e, view) = load(&scene_qml(&file, "wall"), &[]);
    // The first read asks for the file; the wait brings it.
    let (mesh, mapped) = the_model(&e, view);
    assert_eq!(mesh, MeshSource::Primitive(Primitive::Rectangle));
    assert!(!mapped, "nothing until the file is read");
    let _ = ljos::render::Picture::new(40, 40).scene(&e, view);
    let (mesh, mapped) = the_model(&e, view);
    assert!(matches!(mesh, MeshSource::Custom(_)), "{mesh:?}");
    assert!(mapped, "{:?}", e.take_warnings());
}

/// `loadPrefix` changes nothing: the map still comes from the
/// `Lightmapper`'s `source`.
#[test]
fn a_load_prefix_leaves_the_map_coming_from_the_source() {
    let dir = dir("prefix");
    let file = dir.join("lightmaps.bin");
    lightmap_file(&file, "wall");
    let qml = scene_qml(&file, "wall").replace(
        r#"key: "wall""#,
        r#"key: "wall"; loadPrefix: "qrc:/elsewhere""#,
    );
    let (e, view) = load(&qml, &[]);
    let _ = the_model(&e, view);
    let _ = ljos::render::Picture::new(40, 40).scene(&e, view);
    let (mesh, mapped) = the_model(&e, view);
    assert!(matches!(mesh, MeshSource::Custom(_)), "{mesh:?}");
    assert!(mapped, "{:?}", e.take_warnings());
}

#[test]
fn a_model_whose_key_the_file_lacks_keeps_its_mesh() {
    let dir = dir("other-key");
    let file = dir.join("lightmaps.bin");
    lightmap_file(&file, "wall");
    let (e, view) = load(&scene_qml(&file, "floor"), &[]);
    let _ = the_model(&e, view);
    let _ = ljos::render::Picture::new(40, 40).scene(&e, view);
    let (mesh, mapped) = the_model(&e, view);
    assert_eq!(mesh, MeshSource::Primitive(Primitive::Rectangle));
    assert!(!mapped);
}

#[test]
fn a_missing_file_draws_the_scene_without_maps_and_warns_of_nothing() {
    let dir = dir("missing");
    let file = dir.join("not-baked.bin");
    let (e, view) = load(&scene_qml(&file, "wall"), &[]);
    let _ = the_model(&e, view);
    let _ = ljos::render::Picture::new(40, 40).scene(&e, view);
    let (mesh, mapped) = the_model(&e, view);
    assert_eq!(mesh, MeshSource::Primitive(Primitive::Rectangle));
    assert!(!mapped);
    let warnings = e.take_warnings();
    assert!(
        !warnings.iter().any(|w| w.contains("Lightmapper")),
        "{warnings:?}"
    );
}

#[test]
fn a_light_s_bake_mode_reaches_the_scene() {
    let dir = dir("mode");
    let (e, view) = load(&scene_qml(&dir.join("x.bin"), "wall"), &[]);
    let scene = scene::build(&e, view);
    let mode = scene
        .walk()
        .iter()
        .find_map(|(_, n, _)| matches!(n.kind, NodeKind::Light(_)).then_some(n.bake_mode));
    assert_eq!(mode, Some(BakeMode::All));
    let settings = scene
        .environment()
        .lightmapper
        .clone()
        .expect("a lightmapper");
    assert_eq!(settings.samples, 4);
    assert_eq!(settings.bounces, 1);
    assert!((settings.texels_per_unit - 0.5).abs() < 1e-6);
}

/// Started with `--bake-lightmaps`, the application bakes the scene it
/// shows, writes the file and the maps before denoising beside it, and
/// quits.
#[test]
fn bake_lightmaps_writes_the_file_and_quits() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("bake");
    let file = dir.join("lightmaps.bin");
    let raw = dir.join("lightmaps.bin.raw");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&raw);
    let (e, view) = load(&scene_qml(&file, "wall"), &["app", "--bake-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    assert!(e.quit_requested(), "{:?}", e.take_warnings());
    let maps = lightmap::read(&std::fs::read(&file).expect("the file")).expect("readable");
    let wall = maps.get("wall").expect("the model's map");
    assert!(wall.width > 0 && wall.height > 0);
    assert!(
        wall.texels.iter().any(|t| t[3] > 0.0 && t[0] > 0.0),
        "the light was baked"
    );
    lightmap::read(&std::fs::read(&raw).expect("the raw file")).expect("readable");
}

/// While it bakes, the application shows a `LightmapperOutputWindow`,
/// which is left saying the bake is done.
#[test]
fn a_bake_shows_its_window_and_ends_it_done() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("window");
    let file = dir.join("lightmaps.bin");
    let _ = std::fs::remove_file(&file);
    let (e, view) = load(&scene_qml(&file, "wall"), &["app", "--bake-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    assert!(e.quit_requested(), "{:?}", e.take_warnings());
    let window = crate::lightmap::bake_window(&e).expect("the bake's window");
    assert!(e.is_alive(window));
    assert_eq!(
        e.read_by_name(window, "title").to_js_string().to_string(),
        "Lightmapper"
    );
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Done"
    );
    assert_eq!(e.read_by_name(window, "progress").to_number(), 1.0);
    assert!(!e.read_by_name(window, "running").to_boolean());
    assert!(file.exists());
}

/// The window from a bake's start: what the bake says reaches it at the
/// next delivery, and its cancel reaches the bake.
fn open() -> (Engine, ObjectId, std::sync::Arc<crate::lightmap::Live>) {
    let (e, _) = load("Item { }", &["app"]);
    let live = std::sync::Arc::new(crate::lightmap::Live::default());
    let window = crate::lightmap::open_window(&e, &live).expect("the window");
    (e, window, live)
}

fn progress(stage: lightmap::Stage, fraction: f32, message: Option<&str>) -> lightmap::Progress {
    lightmap::Progress {
        stage,
        fraction,
        message: message.map(str::to_owned),
    }
}

/// The bake's stage, how far it is and its messages, as it says them,
/// are the window's; news that comes together is shown together.
#[test]
fn the_window_shows_what_the_bake_says() {
    let (e, window, live) = open();
    let platform = Platform::of(&e);
    let post = platform.poster();
    let said = |p: lightmap::Progress| {
        let (live, post) = (live.clone(), post.clone());
        std::thread::spawn(move || live.tell(&post, Some(window), &p))
            .join()
            .expect("told");
    };
    said(progress(lightmap::Stage::Preparing, 0.1, Some("one")));
    said(progress(lightmap::Stage::Baking, 0.5, Some("two")));
    assert_eq!(platform.deliver(&e), 1, "one delivery for both");
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Baking..."
    );
    assert_eq!(e.read_by_name(window, "progress").to_number(), 0.5);
    assert_eq!(
        e.read_by_name(window, "log").to_js_string().to_string(),
        "one\ntwo"
    );
    said(progress(lightmap::Stage::Denoising, 0.9, None));
    platform.deliver(&e);
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Denoising..."
    );
    // A delivery that finds its news already shown changes nothing.
    live.show(&e, window);
    assert_eq!(
        e.read_by_name(window, "progress").to_number(),
        f64::from(0.9_f32)
    );
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Denoising..."
    );
    assert_eq!(
        e.read_by_name(window, "log").to_js_string().to_string(),
        "one\ntwo"
    );
}

/// Cancel in the window cancels the bake once: the window says it is
/// cancelled, and news that comes after changes it no more.
#[test]
fn the_window_s_cancel_cancels_the_bake() {
    let (e, window, live) = open();
    assert!(!live.cancel.load(std::sync::atomic::Ordering::Relaxed));
    e.invoke_by_name(window, "cancel", &[]).expect("cancel");
    assert!(live.cancel.load(std::sync::atomic::Ordering::Relaxed));
    assert!(e.read_by_name(window, "cancelRequested").to_boolean());
    crate::lightmap::ended(&e, Some(window), lightmap::Stage::Cancelled);
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Cancelled"
    );
    assert!(!e.read_by_name(window, "running").to_boolean());
    let platform = Platform::of(&e);
    let post = platform.poster();
    let late = live.clone();
    std::thread::spawn(move || {
        late.tell(
            &post,
            Some(window),
            &progress(lightmap::Stage::Baking, 0.7, Some("late")),
        )
    })
    .join()
    .expect("told");
    platform.deliver(&e);
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Cancelled"
    );
    assert_eq!(e.read_by_name(window, "log").to_js_string().to_string(), "");
}

/// The side of the map a bake of the wall gives it, with its
/// `lightmapBaseResolution` set to `base`.
fn baked_side(name: &str, base: i32) -> u32 {
    let dir = dir(name);
    let file = dir.join("lightmaps.bin");
    let _ = std::fs::remove_file(&file);
    let qml = scene_qml(&file, "wall").replace(
        "usedInBakedLighting: true",
        &format!("usedInBakedLighting: true; lightmapBaseResolution: {base}"),
    );
    let (e, view) = load(&qml, &["app", "--bake-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    let maps = lightmap::read(&std::fs::read(&file).expect("the file")).expect("readable");
    let wall = maps.get("wall").expect("the model's map");
    wall.width.max(wall.height)
}

/// `lightmapBaseResolution` changes nothing: `texelsPerUnit` sizes a map.
#[test]
fn a_base_resolution_leaves_the_map_its_size() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    assert_eq!(
        baked_side("base-small", 128),
        baked_side("base-large", 4096)
    );
}

/// A bake writes only where the application may write.
#[test]
fn a_bake_writes_nothing_where_the_application_may_not() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("refused");
    let file = dir.join("lightmaps.bin");
    let _ = std::fs::remove_file(&file);
    let (e, view) = load(&scene_qml(&file, "wall"), &["app", "--bake-lightmaps"]);
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    assert!(e.quit_requested());
    assert!(!file.exists());
    let window = crate::lightmap::bake_window(&e).expect("the bake's window");
    assert_eq!(
        e.read_by_name(window, "stage").to_js_string().to_string(),
        "Failed",
        "a bake whose file is not written did not end done"
    );
    assert!(!e.read_by_name(window, "running").to_boolean());
    let warnings = e.take_warnings();
    assert!(
        warnings.iter().any(|w| w.contains("Lightmapper")),
        "{warnings:?}"
    );
}

/// Started with `--denoise-lightmaps`, the application reads the maps a
/// bake kept before denoising, writes them denoised as the file, and
/// quits; it bakes nothing.
#[test]
fn denoise_lightmaps_writes_the_file_from_the_raw_maps_and_quits() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("denoise");
    let file = dir.join("lightmaps.bin");
    let raw = dir.join("lightmaps.bin.raw");
    let _ = std::fs::remove_file(&file);
    lightmap_file(&raw, "wall");
    let (e, view) = load(&scene_qml(&file, "wall"), &["app", "--denoise-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    assert!(e.quit_requested(), "{:?}", e.take_warnings());
    // The scene's sigma is 0: the maps come through as they were.
    let maps = lightmap::read(&std::fs::read(&file).expect("the file")).expect("readable");
    let kept = lightmap::read(&std::fs::read(&raw).expect("the raw file")).expect("readable");
    assert_eq!(maps, kept);
}

/// With no maps kept from a bake there is nothing to denoise: the
/// application says which file it lacks and quits.
#[test]
fn denoise_lightmaps_without_raw_maps_warns_and_quits() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("denoise-missing");
    let file = dir.join("lightmaps.bin");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(dir.join("lightmaps.bin.raw"));
    let (e, view) = load(&scene_qml(&file, "wall"), &["app", "--denoise-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..20 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(40, 40).settle(50).png(&e, view);
    }
    assert!(e.quit_requested());
    assert!(!file.exists());
    let warnings = e.take_warnings();
    assert!(
        warnings.iter().any(|w| w.contains("lightmaps.bin.raw")),
        "{warnings:?}"
    );
}

#[test]
fn the_environment_asks_for_a_bake_set_to_anything_but_0() {
    use crate::lightmap::bakes_by_env;
    assert!(!bakes_by_env(None));
    assert!(!bakes_by_env(Some("")));
    assert!(!bakes_by_env(Some("0")));
    assert!(!bakes_by_env(Some(" 0 ")));
    assert!(bakes_by_env(Some("1")));
    assert!(bakes_by_env(Some("yes")));
}

/// A scene of one model drawn by two-squares.mesh's two sub-meshes, used in
/// baked lighting under `key`.
fn sub_mesh_qml(file: &Path, key: &str) -> String {
    format!(
        r##"View3D {{ width: 200; height: 200
               environment: SceneEnvironment {{
                   lightmapper: Lightmapper {{
                       source: "file://{}"; samples: 4; bounces: 1; texelsPerUnit: 0.5
                       denoiseSigma: 0
                   }}
               }}
               OrthographicCamera {{ z: 300 }}
               DirectionalLight {{ bakeMode: Light.BakeModeAll }}
               Model {{
                   source: "file://{}/../../features/quick3d/models/two-squares.mesh"
                   usedInBakedLighting: true
                   bakedLightmap: BakedLightmap {{ key: "{key}" }}
                   materials: [ DefaultMaterial {{ }}, DefaultMaterial {{ }} ]
               }} }}"##,
        file.display(),
        env!("CARGO_MANIFEST_DIR")
    )
}

/// Each sub-mesh node of the scene: its part, its key, and whether it
/// carries a map and is drawn by a mesh laid out for one.
fn sub_meshes(e: &Engine, view: ObjectId) -> Vec<(Option<u32>, Option<String>, bool, bool)> {
    let scene = scene::build(e, view);
    scene
        .walk()
        .iter()
        .filter_map(|(_, n, _)| {
            let NodeKind::Model(m) = &n.kind else {
                return None;
            };
            let b = n.baked.as_ref()?;
            let laid_out = match &m.mesh {
                MeshSource::Custom(g) => g.to_mesh().is_ok_and(|m| !m.lightmap_uvs.is_empty()),
                MeshSource::Primitive(_) => false,
            };
            Some((
                b.part,
                b.key.as_deref().map(str::to_owned),
                b.lightmap.is_some(),
                laid_out,
            ))
        })
        .collect()
}

/// Draws `view` until `done` or a while has gone.
fn draw_until(e: &Engine, view: ObjectId, done: impl Fn() -> bool) {
    for _ in 0..40 {
        if done() {
            return;
        }
        let _ = ljos::render::Picture::new(200, 200)
            .settle(50)
            .scene(e, view);
    }
}

#[test]
fn each_sub_mesh_of_a_mesh_file_takes_its_models_part_in_baked_lighting() {
    let dir = dir("sub-mesh-parts");
    let (e, view) = load(&sub_mesh_qml(&dir.join("none.bin"), "pair"), &[]);
    draw_until(&e, view, || sub_meshes(&e, view).len() == 2);
    let pair = Some("pair".to_owned());
    assert_eq!(
        sub_meshes(&e, view),
        [
            (Some(0), pair.clone(), false, false),
            (Some(1), pair, false, false)
        ],
        "{:?}",
        e.take_warnings()
    );
}

/// A bake of a model drawn by a file's sub-meshes writes one map for its
/// key, with each sub-mesh's run; the next run draws both from it.
#[test]
fn a_model_of_sub_meshes_is_baked_and_drawn_from_the_file() {
    let Some(_turn) = crate::tests::gpu_turn() else {
        return;
    };
    let dir = dir("sub-mesh-bake");
    let file = dir.join("lightmaps.bin");
    let _ = std::fs::remove_file(&file);
    let (e, view) = load(&sub_mesh_qml(&file, "pair"), &["app", "--bake-lightmaps"]);
    Platform::of(&e).allow_files(FileAccess::Write, FileScope::Under(dir.clone()));
    for _ in 0..40 {
        if e.quit_requested() {
            break;
        }
        let _ = ljos::render::Picture::new(200, 200)
            .settle(50)
            .png(&e, view);
    }
    assert!(e.quit_requested(), "{:?}", e.take_warnings());
    let warnings = e.take_warnings();
    assert!(
        !warnings.iter().any(|w| w.contains("Lightmap")),
        "{warnings:?}"
    );
    let maps = lightmap::read(&std::fs::read(&file).expect("the file")).expect("readable");
    let pair = maps.get("pair").expect("the model's map");
    let parts: Vec<u32> = pair.parts.iter().map(|p| p.part).collect();
    assert_eq!(parts, [0, 1]);
    assert!(
        pair.texels.iter().any(|t| t[3] > 0.0 && t[0] > 0.0),
        "the light was baked"
    );

    // The next run.
    let (e, view) = load(&sub_mesh_qml(&file, "pair"), &[]);
    let drawn = || {
        let s = sub_meshes(&e, view);
        s.len() == 2 && s.iter().all(|(_, _, mapped, _)| *mapped)
    };
    draw_until(&e, view, drawn);
    let pair = Some("pair".to_owned());
    assert_eq!(
        sub_meshes(&e, view),
        [
            (Some(0), pair.clone(), true, true),
            (Some(1), pair, true, true)
        ],
        "{:?}",
        e.take_warnings()
    );
}
