//! One linked program for this crate's integration tests instead of one
//! per file: each file is a module here, so its dependencies link once.

mod b0;
mod b0_image;
mod b0_shader;
mod backdrop_shaders;
mod blend;
mod compose;
mod damage;
mod dial;
mod glass_mix;
mod glyphs;
mod gradient;
mod image;
mod raster;
mod scaled;
mod shape;
mod tile;
mod view3d;
