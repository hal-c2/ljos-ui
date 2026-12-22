//! The surfaces that float over the window: the popups that are open
//! (menus, dialogs, drawers, tool tips), each with the item that draws it
//! and its background.

use ljos_controls::{ComboBox, Dialog, Drawer, Menu, ToolTip};
use ljos_design::color::{Srgb, Srgba};
use ljos_engine::{Engine, ObjectId};
use ljos_render::{DrawOp, FrameSnapshot, Paint, Rgba};

use crate::cx::{Cx, ancestors, is_a, number, shown_items};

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

/// Whether a press or a release beside the popup closes it:
/// `Popup.ClosePolicy`'s four pointer flags, outside the popup or outside
/// its parent (doc.qt.io/qt-6/qml-qtquick-controls-popup.html).
pub(crate) fn closes_on_pointer(e: &Engine, popup: ObjectId) -> bool {
    const POINTER: i32 = 0x01 | 0x02 | 0x04 | 0x08;
    close_policy(e, popup) & POINTER != 0
}

/// Whether Escape closes the popup by its `closePolicy`.
pub(crate) fn closes_on_escape(e: &Engine, popup: ObjectId) -> bool {
    const ESCAPE: i32 = 0x10;
    close_policy(e, popup) & ESCAPE != 0
}

fn close_policy(e: &Engine, popup: ObjectId) -> i32 {
    number(e, popup, "closePolicy") as i32
}

/// Whether what `item` is part of covers the window only for now: a popup
/// that a press beside it closes, that closes as the user moves on, or
/// that is there to be answered and closed. The popups of a module's own
/// and of the application are such by their policy. A menu, a tooltip, a
/// dialog, a drawer and a combo box's list are by what they are: one that
/// only Escape or a button closes is still not there to stay.
pub(crate) fn covers_for_now(e: &Engine, item: ObjectId) -> bool {
    std::iter::once(item)
        .chain(ancestors(e, item))
        .filter_map(|a| ljos_controls::item_popup(e, a))
        .any(|p| {
            closes_on_pointer(e, p)
                || is_a::<Menu>(e, p)
                || is_a::<ToolTip>(e, p)
                || is_a::<Dialog>(e, p)
                || is_a::<Drawer>(e, p)
                || object(e, p, "parent").is_some_and(|o| is_a::<ComboBox>(e, o))
        })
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
