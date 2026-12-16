//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.
//!
//! What draws needs the renderer, so each module is built with the features
//! it needs, as each was a `[[test]]` with those `required-features`.

// Shared with frame_counts.rs and timed_frames.rs, which stay programs of
// their own: what they count is the whole process's.
#[cfg(feature = "gpu")]
mod device;
#[cfg(feature = "gpu")]
#[allow(dead_code)]
mod spike_scene;

#[cfg(feature = "gpu")]
mod bottom_up;
#[cfg(feature = "gpu")]
mod copies_and_skins;
#[cfg(feature = "gpu")]
mod custom_geometry;
#[cfg(feature = "gpu")]
mod decoded_once;
#[cfg(all(feature = "gpu", feature = "gltf"))]
mod exported_assets;
#[cfg(feature = "gpu")]
mod gl_backend;
#[cfg(feature = "gpu")]
mod lightmaps;
#[cfg(feature = "gpu")]
mod lights_and_materials;
#[cfg(feature = "gpu")]
mod offscreen;
#[cfg(all(feature = "gpu", feature = "snippets"))]
mod programs_and_post;
#[cfg(feature = "gpu")]
mod shadows;
#[cfg(feature = "gpu")]
mod shared_gpu;
#[cfg(feature = "gpu")]
mod textures_and_probes;
mod webgl2_shaders;
#[cfg(feature = "gpu")]
mod wireframe;
