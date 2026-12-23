//! The surfaces that float over the window: the popups that are open
//! (menus, dialogs, drawers, tool tips), each with the item that draws it
//! and its background.

use std::collections::HashSet;

use ljos_controls::{ComboBox, Dialog, Drawer, Menu, ToolTip};
use ljos_design::color::{Srgb, Srgba};
use ljos_engine::{Engine, ObjectId};
use ljos_render::kurbo::Point;
use ljos_render::{DrawOp, FrameSnapshot, Paint, Rgba};

use crate::cx::{Cx, ancestors, is_a, number, scene_rect, shown_items, within};

pub(crate) struct Surface {
    pub popup: ObjectId,
    /// The item the popup is drawn as.
    pub item: ObjectId,
    pub background: Option<ObjectId>,
}

/// The popups the scene shows, in the order they are drawn.
pub(crate) fn open_surfaces(cx: &Cx) -> Vec<Surface> {
    let e = cx.engine;
    let mut out: Vec<Surface> = Vec::new();
    for item in shown_items(cx) {
        let Some(popup) = ljos_controls::item_popup(e, item) else {
            continue;
        };
        if out.iter().any(|s| s.popup == popup) {
            continue;
        }
        let background = object(e, popup, "background").filter(|b| ljos_quick::is_item(e, *b));
        out.push(Surface {
            popup,
            item,
            background,
        });
    }
    out
}

/// Whether a click somewhere in the window closes the popup. Its
/// `closePolicy` alone does not say so: a popup that fills the window
/// leaves no place beside it to press, and one that closes only outside
/// its parent leaves none when the parent fills the window. So the overlay
/// is asked about a point in each part of the window that the edges of the
/// popup and of its parent divide it into.
///
/// Asked as if no other popup were above it: one that is covers it for
/// reasons of its own.
pub(crate) fn closes_on_pointer(cx: &Cx, popup: ObjectId) -> bool {
    let e = cx.engine;
    let window = cx.scene.viewport();
    let (mut xs, mut ys) = (vec![window.x0, window.x1], vec![window.y0, window.y1]);
    let edges = [
        ljos_controls::popup_item(e, popup),
        object(e, popup, "parent"),
    ];
    for r in edges.into_iter().flatten().filter_map(|i| scene_rect(e, i)) {
        xs.extend([r.x0, r.x1]);
        ys.extend([r.y0, r.y1]);
    }
    let (xs, ys) = (
        middles(xs, window.x0, window.x1),
        middles(ys, window.y0, window.y1),
    );
    xs.iter().any(|x| {
        ys.iter()
            .any(|y| ljos_controls::popup_closes_at(e, popup, Point::new(*x, *y)))
    })
}

/// The middle of each part `cuts` divide `from` to `to` into. A part under
/// a pixel wide is left out: nobody presses there.
fn middles(mut cuts: Vec<f64>, from: f64, to: f64) -> Vec<f64> {
    for c in &mut cuts {
        *c = c.clamp(from, to);
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .filter(|w| w[1] - w[0] >= 1.0)
        .map(|w| (w[0] + w[1]) / 2.0)
        .collect()
}

/// Whether Escape closes the popup by its `closePolicy`.
pub(crate) fn closes_on_escape(e: &Engine, popup: ObjectId) -> bool {
    const ESCAPE: i32 = 0x10;
    number(e, popup, "closePolicy") as i32 & ESCAPE != 0
}

/// The open popups that cover the window only for now, as the items that
/// draw them: a popup that a click beside it closes, that closes as the
/// user moves on, or that is there to be answered and closed. The popups
/// of a module's own and of the application are such by what the overlay
/// does. A menu, a tooltip, a dialog, a drawer and a combo box's list are
/// by what they are: one that only Escape or a button closes is still not
/// there to stay.
pub(crate) struct ForNow(HashSet<ObjectId>);

impl ForNow {
    pub(crate) fn of(cx: &Cx) -> ForNow {
        let e = cx.engine;
        let passes = |p: ObjectId| {
            is_a::<Menu>(e, p)
                || is_a::<ToolTip>(e, p)
                || is_a::<Dialog>(e, p)
                || is_a::<Drawer>(e, p)
                || object(e, p, "parent").is_some_and(|o| is_a::<ComboBox>(e, o))
                || closes_on_pointer(cx, p)
        };
        ForNow(
            open_surfaces(cx)
                .into_iter()
                .filter(|s| passes(s.popup))
                .map(|s| s.item)
                .collect(),
        )
    }

    /// Whether `cover` goes away from over `covered` with a popup it is
    /// in. What is in that popup too goes with it, and is never uncovered.
    pub(crate) fn covers(&self, e: &Engine, cover: ObjectId, covered: ObjectId) -> bool {
        std::iter::once(cover)
            .chain(ancestors(e, cover))
            .any(|a| self.0.contains(&a) && !within(e, covered, a))
    }
}

/// An object property, `None` when it holds none.
pub(crate) fn object(e: &Engine, obj: ObjectId, name: &str) -> Option<ObjectId> {
    e.untrack(|| e.read_native(obj, name))
        .as_object()
        .filter(|o| e.is_alive(*o))
}

/// The renderer's premultiplied colour as straight sRGB.
pub(crate) fn straight(c: Rgba) -> Srgba {
    if c.a <= 0.0 {
        return Srgba::TRANSPARENT;
    }
    Srgba::new(c.r / c.a, c.g / c.a, c.b / c.a, c.a)
}

/// A colour a property holds, in sRGB.
pub(crate) fn qcolor(c: ljos_engine::Color) -> Srgba {
    let ch = |v: u16| f32::from(v) / 65535.0;
    Srgba::new(ch(c.r), ch(c.g), ch(c.b), ch(c.a))
}

/// The first rectangle an item paints: its fill, as shown (with the
/// item's opacity), and whether it has a border that can be seen.
pub(crate) fn own_rect(cx: &Cx, snapshot: &FrameSnapshot, item: ObjectId) -> Option<(Srgba, bool)> {
    for p in &snapshot.items {
        if cx.scene.item_of(p.node) != Some(item) {
            continue;
        }
        // A node of the item's that draws nothing (one that only clips or
        // holds others) is passed by: a later one may paint its fill.
        let Some(list) = p.list.as_ref() else {
            continue;
        };
        for op in list.ops() {
            if let DrawOp::Rect { fill, border, .. } = op {
                let fill = match fill {
                    Paint::Solid(c) => straight(*c),
                    _ => continue,
                };
                let fill = Srgba::new(fill.r, fill.g, fill.b, fill.a * p.opacity);
                let edged = border
                    .as_ref()
                    .is_some_and(|b| b.width > 0.0 && !b.paint.is_invisible());
                return Some((fill, edged));
            }
        }
    }
    None
}

/// The colour that covers most of a picture, and the share of it. Of two
/// that cover as much, the one with the greater value, so that the same
/// picture gives the same answer on every run.
pub(crate) fn dominant(colours: impl Iterator<Item = Srgb>) -> Option<(Srgb, f32)> {
    let mut counts: std::collections::HashMap<[u8; 3], usize> = Default::default();
    let mut total = 0usize;
    for c in colours {
        total += 1;
        *counts.entry(c.to_u8()).or_default() += 1;
    }
    let (k, n) = counts.into_iter().max_by_key(|(k, n)| (*n, *k))?;
    Some((
        Srgb::from_u8(k[0], k[1], k[2]),
        n as f32 / total.max(1) as f32,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_divided_where_the_popup_and_its_parent_end() {
        let parts = |cuts: &[f64]| middles([&[0.0, 400.0][..], cuts].concat(), 0.0, 400.0);
        assert_eq!(parts(&[100.0, 300.0]), [50.0, 200.0, 350.0]);
        // Edges beyond the window's divide nothing of it.
        assert_eq!(parts(&[-20.0, 500.0]), [200.0]);
        // Half a pixel beside the popup is no place to press.
        assert_eq!(parts(&[0.5, 400.0]), [200.25]);
    }

    #[test]
    fn of_colours_that_cover_as_much_the_same_one_wins_every_time() {
        let colours: Vec<Srgb> = (0..16u8).map(|i| Srgb::from_u8(i * 16, 0, 0)).collect();
        for _ in 0..8 {
            let (c, share) = dominant(colours.iter().copied()).unwrap();
            assert_eq!(c.to_u8(), [240, 0, 0]);
            assert_eq!(share, 1.0 / 16.0);
            let (c, _) = dominant(colours.iter().rev().copied()).unwrap();
            assert_eq!(c.to_u8(), [240, 0, 0]);
        }
    }
}
