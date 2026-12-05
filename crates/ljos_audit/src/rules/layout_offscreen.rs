//! `layout-offscreen`: something to operate lies outside the window.
//!
//! The item's box in the scene against the window's. What a `Flickable`
//! can scroll into the part of it the window shows is left out, and so is
//! what is shown fully transparent. A Flickable that is itself past the
//! window, or as large as what it holds, brings nothing back (the list of
//! a popup opened past the window's edge).
//!
//! A stop of the Tab order may stand outside until it has keyboard focus
//! and come in with it: a "skip to content" link. An audit that may act
//! gives each such stop focus as Tab gives it, lets what that started
//! run, and measures it there; only one still outside is reported. An
//! audit that may not act measures it as it stands, and so does one that
//! may for the stops past the most it focuses.

use std::collections::HashSet;

use ljos_engine::{Engine, ObjectId};
use ljos_quick::focus::{FocusReason, force_active_focus};
use ljos_quick::{Flickable, Item};
use ljos_render::kurbo::Rect;

use crate::acting::{Act, hold_focus, restore_focus};
use crate::cx::{
    Cx, acted_on, ancestors, is_a, number, overhang, overhang_words, scene_rect, shown_opacity,
    words,
};
use crate::focus_walk::rounds;

/// No audit focuses more than this many stops to see them come in.
pub(crate) const MOST: usize = 64;

/// Whether a Flickable that holds `item` (its box `rect`) can scroll it
/// into the part of that Flickable the window shows. A `ScrollView`
/// scrolls with the Flickable it holds; one with none is taken at its
/// word.
fn scrolls_into_view(engine: &Engine, item: ObjectId, rect: Rect, window: Rect) -> bool {
    for a in ancestors(engine, item) {
        if is_a::<ljos_controls::ScrollView>(engine, a)
            && !ancestors(engine, item)
                .take_while(|b| *b != a)
                .any(|b| is_a::<Flickable>(engine, b))
        {
            return true;
        }
        if !is_a::<Flickable>(engine, a) {
            continue;
        }
        let Some(shown) = scene_rect(engine, a).map(|r| r.intersect(window)) else {
            continue;
        };
        if shown.width() <= 0.0 || shown.height() <= 0.0 {
            continue;
        }
        let n = |name: &str| number(engine, a, name);
        // How far what it holds can move each way along an axis: back to
        // its origin, and on to its far end.
        let room = |at: f64, origin: f64, content: f64, size: f64| {
            let last = origin + (content - size).max(0.0);
            ((last - at).max(0.0), (at - origin).max(0.0))
        };
        let (left, right) = room(n("contentX"), n("originX"), n("contentWidth"), n("width"));
        let (up, down) = room(n("contentY"), n("originY"), n("contentHeight"), n("height"));
        // Brought in when moved far enough to cross into what shows.
        let fits = |past_far: f64, past_near: f64, towards_near: f64, towards_far: f64| {
            (past_far <= 0.0 || towards_near > past_far)
                && (past_near <= 0.0 || towards_far > past_near)
        };
        if fits(rect.x0 - shown.x1, shown.x0 - rect.x1, left, right)
            && fits(rect.y0 - shown.y1, shown.y0 - rect.y1, up, down)
        {
            return true;
        }
    }
    false
}

/// How `item` lies outside the window where nothing brings it in:
/// `wholly` or `partly`, and past which edges by how much.
fn outside(cx: &Cx, item: ObjectId) -> Option<(&'static str, String)> {
    let window = cx.scene.viewport();
    let rect = scene_rect(cx.engine, item)?;
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let past = overhang_words(overhang(rect, window))?;
    if scrolls_into_view(cx.engine, item, rect, window) || shown_opacity(cx.engine, item) <= 0.0 {
        return None;
    }
    let gone = rect.intersect(window);
    let how = if gone.width() <= 0.0 || gone.height() <= 0.0 {
        "wholly"
    } else {
        "partly"
    };
    Some((how, past))
}

fn has_active_focus(e: &Engine, item: ObjectId) -> bool {
    e.untrack(|| e.read(item, Item::ACTIVE_FOCUS.index))
        .to_boolean()
}

/// One thing outside the window: how, and past which edges by how much.
type Outside = (ObjectId, &'static str, String);

/// What lies outside the window as the scene is now, and the stops of
/// the Tab order among it that have no keyboard focus, which an audit
/// that may act measures again with focus. Without acting, those are
/// what lies outside too.
fn found(cx: &Cx) -> (Vec<Outside>, Vec<Outside>) {
    let mut out = Vec::new();
    let mut unfocused = Vec::new();
    let mut stops: Option<HashSet<ObjectId>> = None;
    for (key, _, data) in cx.nodes().iter() {
        if !acted_on(data) {
            continue;
        }
        let Some(item) = cx.item(*key) else { continue };
        let Some((how, past)) = outside(cx, item) else {
            continue;
        };
        if cx.options.act
            && !has_active_focus(cx.engine, item)
            && stops
                .get_or_insert_with(|| {
                    rounds(cx)
                        .into_iter()
                        .flat_map(|(_, round)| round)
                        .collect()
                })
                .contains(&item)
        {
            unfocused.push((item, how, past));
        } else {
            out.push((item, how, past));
        }
    }
    (out, unfocused)
}

fn message(cx: &Cx, item: ObjectId, how: &str, past: &str) -> String {
    let window = cx.scene.viewport();
    format!(
        "{} lies {how} outside the {}x{} window, past {past}",
        words(cx, item),
        window.width(),
        window.height()
    )
}

pub(crate) fn check(cx: &mut Cx) {
    for (item, how, past) in found(cx).0 {
        let message = message(cx, item, how, &past);
        let f = cx.report("layout-offscreen", Some(item), message);
        f.measured = Some(format!("past {past}"));
    }
}

/// The stops of the Tab order that lie outside the window without focus,
/// given focus as Tab gives it and looked at once what that started has
/// run. Focus is put back as it was, for the reason it had.
pub(crate) fn focused(act: &mut Act) {
    act.rest();
    let mut stops = found(&act.cx()).1;
    if stops.is_empty() {
        return;
    }
    // Past the most an audit focuses, a stop is reported as it stands, as
    // an audit that may not act reports it: left out, it would vanish from
    // the report, and the reading pass leaves every stop to this one.
    let beyond: Vec<(ObjectId, String, String)> = {
        let cx = act.cx();
        stops
            .split_off(stops.len().min(MOST))
            .into_iter()
            .map(|(stop, how, past)| {
                let message = format!(
                    "{}; not given keyboard focus to see whether it comes in, as an audit \
                     focuses at most {MOST} stops",
                    message(&cx, stop, how, &past)
                );
                (stop, message, past)
            })
            .collect()
    };
    let held = hold_focus(act);
    let mut still = Vec::new();
    for (stop, _, _) in stops {
        force_active_focus(act.engine, stop, FocusReason::Tab);
        act.finish();
        let cx = act.cx();
        if let Some((how, past)) = outside(&cx, stop) {
            let message = format!(
                "{}, even with keyboard focus",
                message(&cx, stop, how, &past)
            );
            still.push((stop, message, past));
        }
    }
    restore_focus(act, &held);
    act.rest();
    for (stop, message, past) in still {
        let f = act.report("layout-offscreen", Some(stop), message);
        f.measured = Some(format!("past {past} with focus"));
    }
    for (stop, message, past) in beyond {
        let f = act.report("layout-offscreen", Some(stop), message);
        f.measured = Some(format!("past {past}"));
    }
}
