//! The wgpu painter's backdrop materials: what comes before egui-wgpu's
//! window pass.
//!
//! Sources: docs/ARCHITECTURE.md §7.1.1; `ljos_egui::backdrop_wgpu`, which
//! draws them; the public API of egui-wgpu 0.37's winit painter.

use std::sync::Arc;

use egui_winit::winit::window::Window;

/// Draws the part of the frame up to its last backdrop material into
/// `ljos_egui`'s canvas, and returns what egui-wgpu draws into the window
/// in place of `primitives`. `None` when the frame has no backdrop, or no
/// device: it is drawn as it is.
///
/// The textures have been uploaded (`wgpu_upload`), so the segments see
/// this frame's glyphs and images.
pub(crate) fn draw_beneath(
    painter: &egui_wgpu::winit::Painter,
    window: &Arc<Window>,
    pixels_per_point: f32,
    clear: [f32; 4],
    primitives: &[egui::ClippedPrimitive],
) -> Option<Vec<egui::ClippedPrimitive>> {
    let state = painter.render_state()?;
    // The size egui-wgpu configures its surface to, and so the size of the
    // texture it then draws the canvas into.
    let size = window.inner_size();
    ljos_egui::backdrop_wgpu::draw_backdrops(
        &state,
        [size.width, size.height],
        pixels_per_point,
        clear,
        primitives,
    )
}
