//! Coverage of a glyph's outline, a byte a pixel.
//!
//! Each edge of the outline, once its curves are cut into lines, is cut
//! again where it crosses a pixel's border, row or column. The piece of an
//! edge inside one pixel adds the area between itself and the pixel's right
//! side, signed by whether it goes up or down, to that pixel, and the rest
//! of its height to the pixel after it. Summing a row from the left then
//! gives each pixel the signed area of the outline inside it: the
//! non-zero winding fill, exact for straight edges, which is all a glyph
//! needs once its curves are flat to a twentieth of a pixel.

use skrifa::outline::OutlinePen;

/// How far a flattened curve may stray from the curve, in pixels.
const TOLERANCE: f32 = 0.05;

/// The most lines one curve is cut into.
const MAX_STEPS: u32 = 64;

/// A glyph's coverage and where it sits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// Its left column from the pen.
    pub left: i32,
    /// Its top row above the baseline.
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// Rows from the top, a byte a pixel.
    pub coverage: Vec<u8>,
}

/// An outline drawn into lines, with y pointing down and the pen at the
/// origin.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    lines: Vec<[f32; 4]>,
    start: (f32, f32),
    at: (f32, f32),
    /// The tangent of a synthesized slant: x moves right by this much a
    /// pixel up.
    skew: f32,
}

impl Lines {
    pub(crate) fn new(skew: f32) -> Self {
        Self {
            skew,
            ..Self::default()
        }
    }

    /// From font space (y up) to the pixel grid (y down), slanted.
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (x + self.skew * y, -y)
    }

    fn line(&mut self, to: (f32, f32)) {
        if to != self.at {
            self.lines.push([self.at.0, self.at.1, to.0, to.1]);
        }
        self.at = to;
    }

    fn steps(deviation: f32) -> u32 {
        // A curve cut into n lines strays by about its control polygon's
        // bend over 8n² (for a quadratic; a cubic's bound is close).
        let n = (deviation / (8.0 * TOLERANCE)).sqrt().ceil();
        (n as u32).clamp(1, MAX_STEPS)
    }

    /// The coverage of everything drawn; none where it is wider or taller
    /// than a bake measures a mask, which is never allocated.
    pub(crate) fn fill(mut self) -> Option<Drawn> {
        self.close();
        if self.lines.is_empty() {
            return Some(Drawn::default());
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for l in &self.lines {
            x0 = x0.min(l[0]).min(l[2]);
            x1 = x1.max(l[0]).max(l[2]);
            y0 = y0.min(l[1]).min(l[3]);
            y1 = y1.max(l[1]).max(l[3]);
        }
        let largest = f32::from(u16::MAX);
        if !(x1 - x0 < largest && y1 - y0 < largest) {
            return None;
        }
        let (left, top) = (x0.floor() as i32, y0.floor() as i32);
        let width = (x1.ceil() as i32 - left).max(1) as usize;
        let height = (y1.ceil() as i32 - top).max(1) as usize;
        if width > usize::from(u16::MAX) || height > usize::from(u16::MAX) {
            return None;
        }
        // One column more than the glyph: the rest of an edge's height in
        // its last column goes there, and is never read.
        let stride = width + 1;
        let mut acc = vec![0f32; stride * height];
        for l in &self.lines {
            let (ax, ay) = (l[0] - left as f32, l[1] - top as f32);
            let (bx, by) = (l[2] - left as f32, l[3] - top as f32);
            edge(&mut acc, stride, width, height, (ax, ay), (bx, by));
        }
        let mut coverage = Vec::with_capacity(width * height);
        for row in acc.chunks(stride) {
            let mut sum = 0f32;
            for a in &row[..width] {
                sum += a;
                coverage.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8);
            }
        }
        Some(Drawn {
            left,
            top: -top,
            width: width as u32,
            height: height as u32,
            coverage,
        })
    }

    fn close(&mut self) {
        let start = self.start;
        self.line(start);
    }
}

/// Adds the edge from `a` to `b`, in the glyph's pixels, to `acc`.
fn edge(acc: &mut [f32], stride: usize, width: usize, height: usize, a: (f32, f32), b: (f32, f32)) {
    if a.1 == b.1 {
        return;
    }
    let (top, bottom) = if a.1 < b.1 { (a, b) } else { (b, a) };
    // Downward edges add, upward ones take away.
    let dir = if a.1 < b.1 { 1.0 } else { -1.0 };
    let slope = (bottom.0 - top.0) / (bottom.1 - top.1);
    let x_at = |y: f32| top.0 + (y - top.1) * slope;
    let first = top.1.floor().max(0.0) as usize;
    let last = (bottom.1.ceil() as usize).min(height);
    for row in first..last {
        let ya = top.1.max(row as f32);
        let yb = bottom.1.min(row as f32 + 1.0);
        if yb <= ya {
            continue;
        }
        let (xa, xb) = (x_at(ya), x_at(yb));
        let line = &mut acc[row * stride..(row + 1) * stride];
        row_piece(line, width, (xa, ya), (xb, yb), dir);
    }
}

/// The piece of an edge inside one row, cut where it crosses a column.
fn row_piece(line: &mut [f32], width: usize, a: (f32, f32), b: (f32, f32), dir: f32) {
    let (l, r) = if a.0 <= b.0 { (a, b) } else { (b, a) };
    let dy = (b.1 - a.1).abs();
    let span = r.0 - l.0;
    let mut x = l.0;
    while x < r.0 || (span == 0.0 && x == l.0) {
        let next = if span == 0.0 {
            x
        } else {
            (x.floor() + 1.0).min(r.0)
        };
        // The share of the height this piece of the edge covers.
        let share = if span == 0.0 {
            dy
        } else {
            dy * (next - x) / span
        };
        let mid = (x + next) / 2.0;
        let column = (mid.floor().max(0.0) as usize).min(width - 1);
        let right = (mid - column as f32).clamp(0.0, 1.0);
        line[column] += dir * share * (1.0 - right);
        line[column + 1] += dir * share * right;
        if span == 0.0 {
            break;
        }
        x = next;
    }
}

impl OutlinePen for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        let p = self.point(x, y);
        self.start = p;
        self.at = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.line(p);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let p0 = self.at;
        let p1 = self.point(cx0, cy0);
        let p2 = self.point(x, y);
        let bend = (p0.0 - 2.0 * p1.0 + p2.0).hypot(p0.1 - 2.0 * p1.1 + p2.1);
        let n = Self::steps(bend);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let q = (
                u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            );
            self.line(q);
        }
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let p0 = self.at;
        let p1 = self.point(cx0, cy0);
        let p2 = self.point(cx1, cy1);
        let p3 = self.point(x, y);
        let bend = (p0.0 - 2.0 * p1.0 + p2.0)
            .hypot(p0.1 - 2.0 * p1.1 + p2.1)
            .max((p1.0 - 2.0 * p2.0 + p3.0).hypot(p1.1 - 2.0 * p2.1 + p3.1));
        // A cubic's second difference counts three times a quadratic's.
        let n = Self::steps(bend * 3.0 / 4.0 * 2.0);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let q = (
                a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
            );
            self.line(q);
        }
    }

    fn close(&mut self) {
        Lines::close(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Drawn {
        let mut l = Lines::new(0.0);
        l.move_to(x0, y0);
        l.line_to(x1, y0);
        l.line_to(x1, y1);
        l.line_to(x0, y1);
        l.fill().expect("a square a bake measures")
    }

    #[test]
    fn a_shape_wider_than_a_bake_measures_is_not_filled() {
        // 70000 pixels across and one down: the coverage would be wider
        // than a glyph's width holds.
        let mut l = Lines::new(0.0);
        l.move_to(0.0, 0.0);
        l.line_to(70_000.0, 0.0);
        l.line_to(70_000.0, -1.0);
        l.line_to(0.0, -1.0);
        assert_eq!(l.fill(), None);
    }

    #[test]
    fn a_square_on_the_grid_covers_its_pixels_fully() {
        let d = square(1.0, 0.0, 3.0, 2.0);
        assert_eq!((d.left, d.top, d.width, d.height), (1, 2, 2, 2));
        assert_eq!(d.coverage, vec![255; 4]);
    }

    #[test]
    fn a_square_off_the_grid_covers_its_edges_in_part() {
        // Half a pixel in from every side of a 3 by 3 box.
        let d = square(0.5, 0.5, 2.5, 2.5);
        assert_eq!((d.left, d.top, d.width, d.height), (0, 3, 3, 3));
        assert_eq!(
            d.coverage,
            vec![64, 128, 64, 128, 255, 128, 64, 128, 64],
            "corners a quarter, sides a half, the middle whole"
        );
    }

    #[test]
    fn a_triangle_covers_half_its_box() {
        let mut l = Lines::new(0.0);
        l.move_to(0.0, 0.0);
        l.line_to(4.0, 0.0);
        l.line_to(4.0, 4.0);
        let d = l.fill().expect("a triangle a bake measures");
        let total: u32 = d.coverage.iter().map(|&c| u32::from(c)).sum();
        assert_eq!(d.width * d.height, 16);
        assert!((total as f32 / 255.0 - 8.0).abs() < 0.1, "{total}");
    }

    #[test]
    fn winding_either_way_covers_alike() {
        let a = square(0.25, 0.0, 2.75, 3.0);
        let b = square(2.75, 3.0, 0.25, 0.0);
        assert_eq!(a, b);
    }
}
