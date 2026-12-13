//! Retained render tree, display lists, compose, hit testing and backends.
//!
//! See ARCHITECTURE.md sections 7.1 and 7.2. The crate has two backends:
//!
//! * **R** ([`VelloCpuReference`]): deterministic vello_cpu renderer for tests,
//!   Qt comparison and GPU-less fallback.
//! * **B0** (`b0` module, feature `b0`, default on): epaint shapes with cached
//!   meshes. It and its private modules (`b0_shape`, `glyph_atlas`,
//!   `image_atlas`) are the only places in this crate that name egui.

mod backdrop;
mod backend;
mod blend;
mod canvas;
mod compose;
mod damage;
mod display_list;
mod glyph;
mod image;
mod raster;
mod rgba;
pub mod scene3d;
mod shader;
mod shape;
mod tree;

#[cfg(feature = "b0")]
pub mod b0;
#[cfg(feature = "b0")]
mod b0_shape;
#[cfg(feature = "b0")]
mod glyph_atlas;
#[cfg(feature = "b0")]
mod image_atlas;

pub use backdrop::{
    BLUR_PASS_SIZE, BLUR_TAIL_SCALE, BLUR_WGSL, BackdropFrame, BackdropOp, BackdropShadow,
    BackdropShape, BackdropTally, BlurPlan, Captured, Field, GLASS_WGSL, GlassUniforms, HYSTERESIS,
    LENS_FALLOFF, LENS_KNOTS, LEVEL_SIGMA, LensProfile, MAX_LEVELS, MAX_SHAPES, MIN_SLOPE,
    Material, Placement, QUAD_SIZE, RIM_SPIKE_WIDTH, SaturationLuma, TONE_WIDTH, Tier,
    beneath_fingerprint, blur_pass_uniforms, blur_passes, blur_plan, frost_plans, glass_cpu,
    glass_uniforms, is_dark, lightness, lightness_beneath, quad_uniforms, resident_mean,
};
pub use backend::{
    BackendMemory, EncodeStats, FrameView, MemoryPressure, RenderBackend, RenderError, RgbaImage,
};
pub use blend::{BLEND_UNIFORMS_SIZE, BLEND_WGSL, BlendMode, blend_uniforms};
pub use canvas::{CanvasPaint, CanvasPainter, CanvasShadow, DrawState};
pub use compose::{
    ClipEntry, ClipId, ComposeStats, FrameSnapshot, PaintItem, hit_test, hit_test_seen,
    is_axis_aligned,
};
pub use damage::{PixelRect, frame_damage, merge as merge_damage};
pub use display_list::{
    Border, Brush, BrushGradient, Decorations, DisplayList, DisplayListBuilder, DisplayListId,
    DrawOp, EmbedId, FillRule, GlyphRun, GradientGeometry, GradientStop, ImageBrush, Insets,
    LinearGradient, Paint, PaintContent, PaintCx, PathStyle, PositionedGlyph, ShapeStyle, Spread,
    TextAlign, TileMode, fill_area,
};
pub use glyph::{
    FontTables, GlyphOutlines, Os2Table, color_glyph_ink, font_tables, glyph_advances,
    glyph_ink_bounds, run_has_color_glyphs,
};
pub use image::{
    ImageAlign, ImageBlit, ImageEncoding, ImageError, ImageFit, ImageHandle, ImagePlacement,
    MakeAgain, PixelData, WeakImage, image_blit, nine_patch_blits, painted_size, place_image,
};
pub use ljos_3d;
/// The programs a [`ShaderOp`] runs.
pub use ljos_shader;
pub use raster::{RasterConfig, TextMode, VelloCpuReference};
pub use rgba::Rgba;
pub use shader::{Cull, ShaderOp, ShaderTexture, Viewport};
pub use tree::{ClipSpec, Dirty, LayerSpec, NodeId, RenderNode, RenderTree, TreeError, TreeMemory};

/// Geometry types. Re-exported from vello_cpu so the whole workspace sees one
/// version of kurbo and peniko.
pub use vello_cpu::{kurbo, peniko};
