//! Ljós's 3D: the scene a `View3D` shows and the renderer that draws it.
//!
//! The crate knows neither egui nor the engine (ARCHITECTURE.md §7.8). The
//! QtQuick3D types write a [`Scene`]; a host draws it with a [`Renderer`]
//! on a wgpu device of its own choosing: egui-wgpu's in the desktop shell,
//! a browser's behind a `<canvas>` on the web. Without the `gpu` feature
//! the crate is the scene alone and links no wgpu.

// Android has no native thread locals, and std's fallback for them turns a
// `const { }` initialiser into the same lazy function as any other, which
// this lint then reports. Every initialiser here is checked on Linux.
#![cfg_attr(
    target_os = "android",
    allow(
        clippy::missing_const_for_thread_local,
        reason = "a false report where thread locals are not native"
    )
)]

pub mod cube;
pub mod custom;
pub mod fetch;
pub mod geometry;
#[cfg(feature = "gltf")]
pub mod gltf;
pub mod instancing;
pub mod lightmap;
pub mod math;
pub mod mesh;
pub mod mesh_file;
#[cfg(feature = "gltf")]
pub mod obj;
pub mod particles;
pub mod pick;
pub mod qml;
pub mod scene;
pub mod sky;
pub mod slot;
#[cfg(feature = "snippets")]
pub mod snippet;
pub mod stats;
pub mod texture;
pub mod texture_data;

// Only the readers behind `gltf` (glTF and OBJ) need a budget yet; another
// reader that counts what a file grows to takes this cfg off.
#[cfg(feature = "gpu")]
mod batch;
#[cfg(feature = "gltf")]
mod budget;
#[cfg(feature = "gpu")]
mod copies;
#[cfg(feature = "gpu")]
mod counted;
#[cfg(feature = "gpu")]
mod gbuffer;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
mod gpu_extra;
#[cfg(feature = "host")]
pub mod host;
#[cfg(feature = "gpu")]
mod ibl;
#[cfg(feature = "gpu")]
mod maps;
#[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
pub mod offscreen;
#[cfg(feature = "gpu")]
mod post;
#[cfg(feature = "gpu")]
mod programs;
#[cfg(feature = "gpu")]
mod screen;
#[cfg(feature = "gpu")]
mod shadow;
#[cfg(feature = "gpu")]
pub mod surface;
#[cfg(feature = "gpu")]
mod timing;
#[cfg(feature = "gpu")]
mod uniform_slots;
#[cfg(feature = "gpu")]
mod uploads;
#[cfg(feature = "gpu")]
mod wire;

pub use cube::CubePixels;
pub use custom::{
    Adjustments, AmbientOcclusion, Blend, BufferFormat, CustomMaterial, DepthDraw, DepthOfField,
    Effect, EffectBuffer, Glow, GlowBlend, Illumination, LensFlare, Lut, MorphTexels, Morphing,
    Morphs, Pass, PassTexture, PostProcess, Program, ProgramKind, Reflections, Screen, Sky, SkyId,
    SkyboxMode, UniformKind, UniformValue, Vignette,
};
pub use fetch::Fetch;
pub use geometry::{
    Attribute, ComponentType, CustomGeometry, GeometryError, PrimitiveType, Semantic, Subset,
};
pub use instancing::{Instance, InstanceTable, Instancing, Skin};
pub use scene::{
    AlphaMode, Background, BakeMode, BakedLighting, Camera, Cascades, Color, CullMode, DebugView,
    DefaultMaps, DefaultMaterial, Environment, Fade, Light, LightProbe, Lighting, Lightmapper,
    Material, MaterialOverride, MeshSource, Model, Node, NodeId, NodeKind, Primitive,
    PrincipledMaps, PrincipledMaterial, Resident, Scene, Shadow, SpecularGlossy, Tonemap,
    Transform,
};
pub use slot::SceneSlot;
pub use texture::{
    Channel, Filter, PixelEncoding, Sampling, Texture, TextureImage, TexturePixels, Tiling,
    UvTransform, fresh_pixels_id,
};

#[cfg(feature = "gpu")]
pub use gpu::{Renderer, Target, TextureBytes};
#[cfg(feature = "gpu")]
pub use surface::{Gpu, SurfaceView, SurfaceViewError};
#[cfg(feature = "gpu")]
pub use timing::{TIMED_EVERY, device_limits, timing_features, varying_limit};
#[cfg(feature = "gpu")]
pub use wire::wireframe_features;
