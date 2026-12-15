//! The cameras whose projection the app gives (`CustomCamera`,
//! `FrustumCamera`) and `DebugSettings`, what a scene environment draws in
//! place of its shading.

use ljos::ljos_engine::WriteKind;
use ljos::prelude::*;

use ljos::item::ljos_3d::qml::defaults as d;
use ljos::item::ljos_3d::qml::enums::material_override as mo;

use crate::node::{Camera, PerspectiveCamera, SceneEnvironment};

/// `CustomCamera`: projects through the matrix the app gives, written as
/// OpenGL's (depth from -1 to 1), as Qt takes it.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick3D", name = "CustomCamera", extends = Camera)]
pub struct CustomCamera {
    #[ljos(base)]
    pub camera: Camera,
    /// A `matrix4x4`; the identity until one is given, as in Qt.
    #[ljos(notify)]
    pub projection: Value,
}

#[ljos_impl]
impl CustomCamera {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        // Made only when read, and only where QML gave no matrix: most
        // cameras are given theirs.
        let p = CustomCamera::PROJECTION.index;
        let given = !matches!(
            cx.engine.provenance(cx.this, p),
            Some(ljos::ljos_engine::Provenance::Default) | None
        );
        if given {
            return Ok(());
        }
        cx.engine.bind_on_read(cx.this, p, |e, obj, prop| {
            e.bind_initial(obj, prop, identity)
        })
    }
}

fn identity(e: &Engine) -> Value {
    let mut rows = [0.0; 16];
    for i in 0..4 {
        rows[i * 5] = 1.0;
    }
    ljos::item::matrix_value(e, rows)
}

/// `FrustumCamera`: a perspective camera whose near plane is bounded by
/// `left`, `right`, `top` and `bottom`, so the view can be off centre.
/// Its field of view is not used.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick3D", name = "FrustumCamera", extends = PerspectiveCamera)]
pub struct FrustumCamera {
    #[ljos(base)]
    pub perspective: PerspectiveCamera,
    #[ljos(notify)]
    pub top: f64,
    #[ljos(notify)]
    pub bottom: f64,
    #[ljos(notify)]
    pub left: f64,
    #[ljos(notify)]
    pub right: f64,
}

impl Default for FrustumCamera {
    fn default() -> Self {
        use d::frustum_camera as f;
        FrustumCamera {
            perspective: PerspectiveCamera::default(),
            top: f::TOP,
            bottom: f::BOTTOM,
            left: f::LEFT,
            right: f::RIGHT,
        }
    }
}

fn debug_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "MaterialOverrides",
        vec![
            ("None", i64::from(mo::NONE)),
            ("BaseColor", i64::from(mo::BASE_COLOR)),
            ("Roughness", i64::from(mo::ROUGHNESS)),
            ("Metalness", i64::from(mo::METALNESS)),
            ("Diffuse", i64::from(mo::DIFFUSE)),
            ("Specular", i64::from(mo::SPECULAR)),
            ("ShadowOcclusion", i64::from(mo::SHADOW_OCCLUSION)),
            ("Emission", i64::from(mo::EMISSION)),
            ("AmbientOcclusion", i64::from(mo::AMBIENT_OCCLUSION)),
            ("Normals", i64::from(mo::NORMALS)),
            ("Tangents", i64::from(mo::TANGENTS)),
            ("Binormals", i64::from(mo::BINORMALS)),
            ("F0", i64::from(mo::F0)),
        ],
    )]
}

/// `DebugSettings`: what a scene environment draws in place of its
/// shading. Every environment has one (`SceneEnvironment.debugSettings`).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "DebugSettings",
    extends = QtObject,
    enums = debug_enums
)]
pub struct DebugSettings {
    #[ljos(base)]
    pub object: QtObject,
    /// Draws each triangle's edges alone (docs/quick3d.md has the
    /// fallback where the adapter cannot draw lines from triangles).
    #[ljos(notify)]
    pub wireframe_enabled: bool,
    /// One part of the shading, drawn alone.
    #[ljos(notify, enumeration = "MaterialOverrides")]
    pub material_override: i32,
    /// Kept: the shadow-debug members below draw nothing yet
    /// (docs/quick3d.md).
    #[ljos(notify)]
    pub disable_shadow_camera_update: bool,
    #[ljos(notify)]
    pub draw_cascades: bool,
    #[ljos(notify)]
    pub draw_directional_light_shadow_boxes: bool,
    #[ljos(notify)]
    pub draw_point_light_shadow_boxes: bool,
    #[ljos(notify)]
    pub draw_scene_cascade_intersection: bool,
    #[ljos(notify)]
    pub draw_shadow_casting_bounds: bool,
    #[ljos(notify)]
    pub draw_shadow_receiving_bounds: bool,
}

impl Default for DebugSettings {
    fn default() -> Self {
        use d::debug_settings as s;
        DebugSettings {
            object: QtObject::default(),
            wireframe_enabled: s::WIREFRAME_ENABLED,
            material_override: s::MATERIAL_OVERRIDE,
            disable_shadow_camera_update: false,
            draw_cascades: false,
            draw_directional_light_shadow_boxes: false,
            draw_point_light_shadow_boxes: false,
            draw_scene_cascade_intersection: false,
            draw_shadow_casting_bounds: false,
            draw_shadow_receiving_bounds: false,
        }
    }
}

/// Gives `env` its `DebugSettings` if it has none yet. Qt's environment
/// holds one from the start, so `debugSettings.wireframeEnabled: true`
/// and a script's `env.debugSettings` both find it.
pub(crate) fn ensure_debug_settings(e: &Engine, env: ObjectId) -> Result<(), EngineError> {
    let prop = SceneEnvironment::DEBUG_SETTINGS.index;
    // One the application gives, or binds, is left as it is, null too: a
    // binding to null now may give settings later.
    let given = !matches!(
        e.provenance(env, prop),
        Some(ljos::ljos_engine::Provenance::Default) | None
    );
    if given || !matches!(e.read(env, prop), Value::Null | Value::Undefined) {
        return Ok(());
    }
    let made = e.create_native(DebugSettings::default(), Some(env))?;
    e.write_internal(env, prop, Value::Object(made), WriteKind::Initial)
}

#[ljos_impl]
impl SceneEnvironment {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        ensure_debug_settings(cx.engine, cx.this)
    }
}

/// Makes the environment's `DebugSettings` before a member is written
/// through it.
pub(crate) fn register(e: &Engine) {
    e.register_made_when_reached(SceneEnvironment::static_meta(), |e, env, name| {
        if name == "debugSettings" {
            e.untrack(|| {
                if let Err(err) = ensure_debug_settings(e, env) {
                    e.warn(format!("debugSettings: {err}"));
                }
            });
        }
    });
}
