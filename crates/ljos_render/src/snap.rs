//! Where text lands on the device's pixel grid: the same rows of pixels
//! whichever backend draws it (R, B0, T).

use peniko::kurbo::{Affine, Rect};

#[cfg(not(feature = "std"))]
#[allow(unused_imports)] // see `crate::float`
use crate::float::FloatExt;

/// True when `t` only scales (by positive factors) and translates, so text
/// stays upright and can be snapped to the pixel grid.
pub(crate) fn is_upright(t: Affine) -> bool {
    let [a, b, c, d, _, _] = t.as_coeffs();
    b.abs() < 1e-6 && c.abs() < 1e-6 && a > 0.0 && d > 0.0
}

/// How far to move a run down, in device pixels, so that its baseline lands on
/// a whole device pixel. Zero for rotated or sheared text.
pub(crate) fn baseline_snap(to_device: Affine, baseline_y: f64) -> f64 {
    if !is_upright(to_device) {
        return 0.0;
    }
    let [_, _, _, d, _, f] = to_device.as_coeffs();
    let y = d * baseline_y + f;
    y.round() - y
}

/// An underline or strike-through bar in device pixels: its top and its ends
/// on whole pixels and at least one pixel thick, so a thin bar does not blur
/// over two rows. Whole-pixel ends also keep the two backends alike: B0 draws
/// the bar as a plain quad, which has hard edges.
/// `None` when the transform is not upright (draw the bar unsnapped then).
pub(crate) fn snap_bar(to_device: Affine, bar: Rect) -> Option<Rect> {
    if !is_upright(to_device) {
        return None;
    }
    let r = to_device.transform_rect_bbox(bar);
    let y0 = r.y0.round();
    let h = r.height().round().max(1.0);
    Some(Rect::new(r.x0.round(), y0, r.x1.round(), y0 + h))
}
