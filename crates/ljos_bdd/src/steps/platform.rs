//! The system's services around the application: the clipboard, its
//! dialogs, drags from and to other applications, permissions, sensors, a
//! position, opened URLs and a window's backdrop.

use cucumber::{given, then, when};
use gherkin::Step;

use crate::backend::{BackendError, OutsideDrag, SystemDialogAnswer};
use crate::world::LjosWorld;

use super::StepResult;

#[given(regex = r#"^"([^"]*)" was copied in another application$"#)]
fn clipboard_given(w: &mut LjosWorld, text: String) -> StepResult {
    w.each(|b| b.platform()?.set_clipboard(&text))
}

#[given(regex = r#"^the HTML "([^"]*)" was copied in another application$"#)]
fn clipboard_html_given(w: &mut LjosWorld, html: String) -> StepResult {
    w.each(|b| b.platform()?.set_clipboard_html(&html))
}

#[given("the system cannot take its dialogs away")]
fn dialogs_stay(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.system_dialogs_stay())
}

// Before the QML: what the application reads at the start.
#[given("the system asks the user before it grants a permission")]
fn permissions_ask(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.permissions_ask())
}

#[given(regex = r#"^the system has a camera named "([^"]+)"$"#)]
fn system_has_camera(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| b.platform()?.add_camera(&name))
}

#[when(regex = r#"^the camera "([^"]+)" captures a ([0-9]+) by ([0-9]+) picture$"#)]
fn camera_captures(w: &mut LjosWorld, name: String, width: u32, height: u32) -> StepResult {
    w.each(|b| b.platform()?.camera_captures(&name, width, height))
}

#[when(regex = r#"^the camera "([^"]+)" is disconnected$"#)]
fn camera_disconnected(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| b.platform()?.camera_disconnected(&name))
}

#[given(regex = r"^the system has an? ([a-z ]+)$")]
fn system_has_sensor(w: &mut LjosWorld, kind: String) -> StepResult {
    w.each(|b| b.platform()?.add_sensor(&kind))
}

#[given(
    regex = r"^the system's position is latitude (-?[0-9.]+), longitude (-?[0-9.]+)(?:, altitude (-?[0-9.]+))?$"
)]
fn system_position(
    w: &mut LjosWorld,
    latitude: f64,
    longitude: f64,
    altitude: String,
) -> StepResult {
    let altitude = altitude.parse().unwrap_or(f64::NAN);
    w.each(|b| b.platform()?.system_position(latitude, longitude, altitude))
}

#[when(
    regex = r"^the system's position moves to latitude (-?[0-9.]+), longitude (-?[0-9.]+)(?:, altitude (-?[0-9.]+))?$"
)]
fn system_position_moves(
    w: &mut LjosWorld,
    latitude: f64,
    longitude: f64,
    altitude: String,
) -> StepResult {
    let altitude = altitude.parse().unwrap_or(f64::NAN);
    w.each(|b| {
        b.platform()?
            .system_position_moves(latitude, longitude, altitude)
    })
}

#[when(regex = r"^the ([a-z ]+) reads (-?[0-9.]+(?:, -?[0-9.]+)*)$")]
fn sensor_reads(w: &mut LjosWorld, kind: String, values: String) -> StepResult {
    let values: Vec<f64> = values
        .split(", ")
        .map(|v| v.parse().map_err(|e| format!("{v:?}: {e}")))
        .collect::<Result<_, _>>()?;
    w.each(|b| b.platform()?.sensor_reads(&kind, &values))
}

#[when(regex = r#"^the user chooses "([^"]+)" in the system dialog$"#)]
fn user_chooses(w: &mut LjosWorld, path: String) -> StepResult {
    w.each(|b| {
        b.platform()?
            .answer_system_dialog(SystemDialogAnswer::Choose(vec![path.clone()]))
    })
}

#[when(regex = r#"^the user chooses the files "([^"]+)" in the system dialog$"#)]
fn user_chooses_files(w: &mut LjosWorld, paths: String) -> StepResult {
    let paths: Vec<String> = paths.split(", ").map(str::to_owned).collect();
    w.each(|b| {
        b.platform()?
            .answer_system_dialog(SystemDialogAnswer::Choose(paths.clone()))
    })
}

#[when(regex = r#"^the user answers "([^"]+)" in the system dialog$"#)]
fn user_answers(w: &mut LjosWorld, button: String) -> StepResult {
    w.each(|b| {
        b.platform()?
            .answer_system_dialog(SystemDialogAnswer::Button(button.clone()))
    })
}

#[when("the user dismisses the system dialog")]
fn user_dismisses(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        b.platform()?
            .answer_system_dialog(SystemDialogAnswer::Dismiss)
    })
}

// The application is not told; it finds out when it asks.
#[when(regex = r#"^"([^"]*)" is copied in another application$"#)]
fn copied_elsewhere(w: &mut LjosWorld, text: String) -> StepResult {
    w.each(|b| b.platform()?.copy_elsewhere(&text))
}

#[when(regex = r"^a picture (\d+) by (\d+) pixels is copied in another application$")]
fn picture_copied_elsewhere(w: &mut LjosWorld, width: u32, height: u32) -> StepResult {
    w.each(|b| b.platform()?.copy_picture_elsewhere(width, height))
}

// A drag from another application, step by step as the window system
// tells it.
#[when(regex = r#"^another application drags the (URL|text) "([^"]*)" over ([-\d.]+), ([-\d.]+)$"#)]
fn outside_drag_one(w: &mut LjosWorld, what: String, data: String, x: f64, y: f64) -> StepResult {
    let format = if what == "URL" {
        "text/uri-list"
    } else {
        "text/plain"
    };
    let formats = vec![(format.to_owned(), data)];
    w.each(|b| {
        b.platform()?.drag_from_outside(&OutsideDrag::Enter {
            formats: formats.clone(),
            at: (x, y),
        })
    })
}

// The table has a `format` and a `data` column.
#[when(regex = r#"^another application drags this over ([-\d.]+), ([-\d.]+):$"#)]
fn outside_drag_formats(w: &mut LjosWorld, x: f64, y: f64, step: &Step) -> StepResult {
    let table = step
        .table
        .as_ref()
        .ok_or_else(|| "the step needs a table of format and data".to_owned())?;
    let formats: Vec<(String, String)> = table
        .rows
        .iter()
        .skip(1)
        .map(|r| (r[0].clone(), r[1].clone()))
        .collect();
    w.each(|b| {
        b.platform()?.drag_from_outside(&OutsideDrag::Enter {
            formats: formats.clone(),
            at: (x, y),
        })
    })
}

// The window system has not handed over what the formats hold yet.
#[when(regex = r#"^another application offers the formats "([^"]*)" over ([-\d.]+), ([-\d.]+)$"#)]
fn outside_drag_offers(w: &mut LjosWorld, formats: String, x: f64, y: f64) -> StepResult {
    let formats = action_names(&formats);
    w.each(|b| {
        b.platform()?.drag_from_outside(&OutsideDrag::Offer {
            formats: formats.clone(),
            at: (x, y),
        })
    })
}

#[when(regex = r#"^the drag from another application moves to ([-\d.]+), ([-\d.]+)$"#)]
fn outside_drag_moves(w: &mut LjosWorld, x: f64, y: f64) -> StepResult {
    w.each(|b| b.platform()?.drag_from_outside(&OutsideDrag::Move((x, y))))
}

#[when("the drag from another application leaves the window")]
fn outside_drag_leaves(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.drag_from_outside(&OutsideDrag::Leave))
}

#[when("the drag from another application is let go")]
fn outside_drag_dropped(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.drag_from_outside(&OutsideDrag::Drop))
}

// What the application told the window system at the last step: whether
// a drop target under the drag takes it, or took the drop.
#[then(regex = r#"^the drag from another application is (taken|not taken)$"#)]
fn outside_drag_taken(w: &mut LjosWorld, which: String) -> StepResult {
    let want = which == "taken";
    w.each(|b| {
        if b.platform()?.outside_drag_taken()? == want {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the drag from another application is {}taken",
                if want { "not " } else { "" }
            )))
        }
    })
}

#[then(regex = r#"^the drag from another application is taken as (copy|move|link)$"#)]
fn outside_drag_taken_as(w: &mut LjosWorld, action: String) -> StepResult {
    w.each(|b| match b.platform()?.outside_drag_action()? {
        Some(a) if a == action => Ok(()),
        Some(a) => Err(BackendError::Failed(format!(
            "the drag from another application is taken as {a}"
        ))),
        None => Err(BackendError::Failed(
            "the drag from another application is not taken".into(),
        )),
    })
}

/// `"copy, move"` as the names it lists.
fn action_names(list: &str) -> Vec<String> {
    list.split(',')
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty())
        .collect()
}

#[given(
    regex = r#"^the drag from another application allows "([^"]*)" and proposes "(copy|move|link)"$"#
)]
fn outside_drags_allow(w: &mut LjosWorld, allowed: String, proposed: String) -> StepResult {
    let allowed = action_names(&allowed);
    w.each(|b| b.platform()?.outside_drags_allow(&allowed, &proposed))
}

#[when(regex = r#"^the drag from another application now proposes "(copy|move|link)"$"#)]
fn outside_drag_proposes(w: &mut LjosWorld, action: String) -> StepResult {
    w.each(|b| {
        b.platform()?
            .drag_from_outside(&OutsideDrag::Propose(action.clone()))
    })
}

// A drag out of the window, as the window system is asked to carry it and
// tells back how it ended.
#[given("the window system carries drags to other applications")]
fn drags_out(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.drags_out())
}

// The table has a `format` and a `data` column.
#[then("the window system is asked to carry a drag out of the window with:")]
fn drag_out_asked_with(w: &mut LjosWorld, step: &Step) -> StepResult {
    let table = step
        .table
        .as_ref()
        .ok_or_else(|| "the step needs a table of format and data".to_owned())?;
    let want: Vec<(String, String)> = table
        .rows
        .iter()
        .skip(1)
        .map(|r| (r[0].clone(), r[1].clone()))
        .collect();
    w.each(|b| match b.platform()?.drag_out_asked()? {
        Some(asked) if asked.formats == want => Ok(()),
        Some(asked) => Err(BackendError::Failed(format!(
            "the drag out of the window offers {:?}",
            asked.formats
        ))),
        None => Err(BackendError::Failed(
            "the window system is asked to carry no drag out of the window".into(),
        )),
    })
}

#[then("the window system is asked to carry no drag out of the window")]
fn no_drag_out_asked(w: &mut LjosWorld) -> StepResult {
    w.each(|b| match b.platform()?.drag_out_asked() {
        Ok(None) | Err(BackendError::NotImplemented(_)) => Ok(()),
        Ok(Some(asked)) => Err(BackendError::Failed(format!(
            "the window system is asked to carry a drag out of the window: {asked:?}"
        ))),
        Err(e) => Err(e),
    })
}

#[then(regex = r#"^the drag out of the window allows "([^"]*)" and proposes "(copy|move|link)"$"#)]
fn drag_out_actions(w: &mut LjosWorld, allowed: String, proposed: String) -> StepResult {
    let allowed = action_names(&allowed);
    w.each(|b| match b.platform()?.drag_out_asked()? {
        Some(asked) if asked.allowed == allowed && asked.proposed == proposed => Ok(()),
        Some(asked) => Err(BackendError::Failed(format!(
            "the drag out of the window allows \"{}\" and proposes \"{}\"",
            asked.allowed.join(", "),
            asked.proposed
        ))),
        None => Err(BackendError::Failed(
            "the window system is asked to carry no drag out of the window".into(),
        )),
    })
}

#[when(regex = r#"^the other application takes the drag out of the window as (copy|move|link)$"#)]
fn drag_out_taken(w: &mut LjosWorld, action: String) -> StepResult {
    w.each(|b| b.platform()?.drag_out_ends(Some(&action)))
}

#[when("the other application turns the drag out of the window down")]
fn drag_out_turned_down(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.drag_out_ends(None))
}

#[then("the drag out of the window was given up")]
fn drag_out_given_up(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        if b.platform()?.drag_out_given_up()? {
            Ok(())
        } else {
            Err(BackendError::Failed(
                "the drag out of the window was not given up".into(),
            ))
        }
    })
}

#[when(regex = r#"^the drag out of the window comes back over ([-\d.]+), ([-\d.]+)$"#)]
fn drag_out_comes_back(w: &mut LjosWorld, x: f64, y: f64) -> StepResult {
    w.each(|b| b.platform()?.drag_out_comes_back((x, y)))
}

// Let go over the window it came from: the window system drops it there
// and tells the source the action the drop was taken with.
#[when("the drag out of the window is let go there")]
fn drag_out_let_go_there(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        let p = b.platform()?;
        p.drag_from_outside(&OutsideDrag::Drop)?;
        let action = p.outside_drag_action()?;
        p.drag_out_ends(action.as_deref())
    })
}

#[when(regex = r#"^the user (grants|denies) the "([^"]+)" permission$"#)]
fn user_answers_permission(w: &mut LjosWorld, how: String, name: String) -> StepResult {
    w.each(|b| b.platform()?.answer_permission(&name, how == "grants"))
}

// Before the QML: the application sets it as it starts, before anything
// could have asked for the permission to show it.
#[given(regex = r"^the application's badge is (\d+) as it starts$")]
fn badge_at_start(w: &mut LjosWorld, count: u32) -> StepResult {
    w.each(|b| b.platform()?.badge_at_start(count))
}

#[then(regex = r"^the system shows (\d+) on the application's icon$")]
fn badge_shown(w: &mut LjosWorld, count: u32) -> StepResult {
    w.each(|b| {
        let shown = b.platform()?.badge_shown()?;
        if shown == count {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system shows {shown} on the application's icon, not {count}"
            )))
        }
    })
}

#[then("the system shows nothing on the application's icon")]
fn badge_shown_nothing(w: &mut LjosWorld) -> StepResult {
    w.each(|b| match b.platform()?.badge_shown()? {
        0 => Ok(()),
        shown => Err(BackendError::Failed(format!(
            "the system shows {shown} on the application's icon"
        ))),
    })
}

#[given("the application may read local files through XMLHttpRequest")]
fn xhr_local_read_given(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.xhr_local_read())
}

// As `ljos run --allow-read=docs` or `--allow-write=docs` says it, of a
// directory beside the QML.
#[given(regex = r#"^the application may (read|write) files under "([^"]+)"$"#)]
fn files_allowed_given(w: &mut LjosWorld, access: String, dir: String) -> StepResult {
    let write = access == "write";
    w.each(|b| b.platform()?.allow_files(write, &dir))
}

#[given("the window system brings no files dragged in from other applications")]
fn no_external_drops_given(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.no_external_drops())
}

#[given(
    regex = r"^the window system draws (glass and blurred backdrops|blurred backdrops but no glass|no backdrops)$"
)]
#[when(
    regex = r"^the window system starts drawing (glass and blurred backdrops|blurred backdrops but no glass|no backdrops)$"
)]
fn backdrop_support(w: &mut LjosWorld, which: String) -> StepResult {
    let (blur, glass) = match which.as_str() {
        "glass and blurred backdrops" => (true, true),
        "blurred backdrops but no glass" => (true, false),
        _ => (false, false),
    };
    w.each(|b| b.platform()?.backdrop_support(blur, glass))
}

#[then(
    regex = r#"^the window system is asked for (no|a (?:(light|dark) )?(blurred|glass)) backdrop behind "([^"]+)"$"#
)]
fn window_backdrop(
    w: &mut LjosWorld,
    which: String,
    look: String,
    kind: String,
    object: String,
) -> StepResult {
    w.each(|b| {
        let asked = b.platform()?.window_backdrop(&object)?;
        // A scenario that names no look leaves it open.
        let same = match &asked {
            None => which == "no",
            Some(a) => a.kind == kind && (look.is_empty() || a.look == look),
        };
        if same {
            Ok(())
        } else {
            let seen = asked.map_or("no".to_owned(), |a| format!("a {} {}", a.look, a.kind));
            Err(BackendError::Failed(format!(
                "the window system is asked for {seen} backdrop behind \"{object}\", not {which}"
            )))
        }
    })
}

#[then(regex = r#"^the window system is asked for the title bar buttons "([^"]*)" on "([^"]+)"$"#)]
fn title_bar_buttons(w: &mut LjosWorld, expected: String, object: String) -> StepResult {
    w.each(|b| {
        let asked = b.platform()?.title_bar_buttons(&object)?;
        let seen = if asked.is_empty() {
            "none".to_owned()
        } else {
            asked.join(", ")
        };
        if seen == expected {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the window system is asked for the title bar buttons \"{seen}\" on \"{object}\", not \"{expected}\""
            )))
        }
    })
}

#[then(regex = r#"^the clipboard holds "([^"]*)"$"#)]
fn clipboard_holds(w: &mut LjosWorld, text: String) -> StepResult {
    w.each(|b| {
        let held = b.platform()?.clipboard()?;
        if held == text {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the clipboard holds {held:?}, expected {text:?}"
            )))
        }
    })
}

#[when(regex = r"^the application copies a picture (\d+) by (\d+) pixels$")]
fn application_copies_picture(w: &mut LjosWorld, width: u32, height: u32) -> StepResult {
    w.each(|b| b.platform()?.copy_picture(width, height))
}

#[then(regex = r"^the clipboard holds a picture (\d+) by (\d+) pixels$")]
fn clipboard_holds_picture(w: &mut LjosWorld, width: u32, height: u32) -> StepResult {
    w.each(|b| match b.platform()?.clipboard_picture()? {
        Some(held) if held == (width, height) => Ok(()),
        Some((w, h)) => Err(BackendError::Failed(format!(
            "the clipboard holds a picture {w} by {h} pixels, expected {width} by {height}"
        ))),
        None => Err(BackendError::Failed(format!(
            "the clipboard holds no picture, expected one {width} by {height} pixels"
        ))),
    })
}

#[then(regex = r#"^the system shows an? "([^"]+)" dialog titled "([^"]*)"$"#)]
fn system_shows(w: &mut LjosWorld, kind: String, title: String) -> StepResult {
    w.each(|b| {
        let shown = b.platform()?.system_dialogs()?;
        if shown.iter().any(|(k, t)| *k == kind && *t == title) {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system shows {shown:?}, not a {kind:?} dialog titled {title:?}"
            )))
        }
    })
}

#[then("the system shows no dialog")]
fn system_shows_none(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        let shown = b.platform()?.system_dialogs()?;
        if shown.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!("the system shows {shown:?}")))
        }
    })
}

#[then(regex = r#"^the system is told that its answer "([^"]+)" was not heard$"#)]
fn system_told_unheard(w: &mut LjosWorld, chosen: String) -> StepResult {
    w.each(|b| {
        let unheard = b.platform()?.unheard_system_answers()?;
        if unheard.contains(&chosen) {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system was told that {unheard:?} was not heard, not {chosen:?}"
            )))
        }
    })
}

#[then(regex = r#"^the system was asked to open "([^"]*)"$"#)]
fn system_opened(w: &mut LjosWorld, url: String) -> StepResult {
    w.each(|b| {
        let opened = b.platform()?.opened_urls()?;
        if opened.contains(&url) {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system was asked to open {opened:?}, not {url:?}"
            )))
        }
    })
}

#[then(regex = r#"^the system asks the user for the "([^"]+)" permission$"#)]
fn system_asks_permission(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| {
        let asked = b.platform()?.permission_requests()?;
        if asked.contains(&name) {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system asks for {asked:?}, not the {name:?} permission"
            )))
        }
    })
}

#[then("the system asks the user for no permission")]
fn system_asks_no_permission(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        let asked = b.platform()?.permission_requests()?;
        if asked.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system asks for {asked:?}"
            )))
        }
    })
}

// Another system than the runner's: what it is named and what its title
// bar covers.

#[given(regex = r#"^the application runs on "([^"]+)"$"#)]
fn platform_os(w: &mut LjosWorld, os: String) -> StepResult {
    w.each(|b| b.platform()?.platform_os(&os))
}

#[given(regex = r"^a title bar covers the top (\d+(?:\.\d+)?) pixels of the window$")]
fn title_bar_over_window(w: &mut LjosWorld, height: f64) -> StepResult {
    w.each(|b| b.platform()?.title_bar_over_window(height))
}

// The system's menu bar (macOS's): what the application shows there and
// what the user chooses in it.

#[given("the system shows menu bars of its own")]
fn system_menu_bar(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.system_menu_bar())
}

fn shown_bar(
    b: &mut dyn crate::backend::Platform,
) -> Result<ljos_platform::SystemBar, BackendError> {
    b.system_menu_bar_shown()?
        .ok_or_else(|| BackendError::Failed("the system shows no menu bar".into()))
}

fn path_of(path: &str) -> Vec<&str> {
    path.split(" > ").collect()
}

#[then("the system's menu bar is:")]
fn system_menu_bar_is(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = super::docstring(step)?;
    w.each(|b| {
        let got = shown_bar(b.platform()?)?.to_string();
        if got.trim_matches('\n') == want.trim_matches('\n') {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system's menu bar is\n{got}not\n{want}"
            )))
        }
    })
}

#[then(
    regex = r#"^the system's menu bar shows "([^"]+)"(?: (enabled|disabled|checked|unchecked))?$"#
)]
fn system_menu_bar_shows(w: &mut LjosWorld, path: String, state: String) -> StepResult {
    w.each(|b| {
        let bar = shown_bar(b.platform()?)?;
        let parts = path_of(&path);
        if parts.len() == 1 {
            return if bar.menus.iter().any(|m| m.title == parts[0]) {
                Ok(())
            } else {
                Err(BackendError::Failed(format!("no menu {path:?} in\n{bar}")))
            };
        }
        let item = bar
            .item(&parts)
            .ok_or_else(|| BackendError::Failed(format!("no item {path:?} in\n{bar}")))?;
        let ok = match state.as_str() {
            "enabled" => item.enabled,
            "disabled" => !item.enabled,
            "checked" => item.checkable && item.checked,
            "unchecked" => item.checkable && !item.checked,
            _ => true,
        };
        if ok {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "{path:?} is not {state}: {item}"
            )))
        }
    })
}

#[then(regex = r#"^the system's menu bar does not show "([^"]+)"$"#)]
fn system_menu_bar_lacks(w: &mut LjosWorld, title: String) -> StepResult {
    w.each(|b| {
        let bar = shown_bar(b.platform()?)?;
        if bar.menus.iter().any(|m| m.title == title) {
            Err(BackendError::Failed(format!("{title:?} is in\n{bar}")))
        } else {
            Ok(())
        }
    })
}

#[then(regex = r#"^the system lists the windows in the menu "([^"]+)"$"#)]
fn system_lists_windows_in(w: &mut LjosWorld, title: String) -> StepResult {
    lists_windows_in(w, Some(&title))
}

#[then("the system lists the windows in no menu")]
fn system_lists_windows_in_no_menu(w: &mut LjosWorld) -> StepResult {
    lists_windows_in(w, None)
}

/// The system lists the windows in the bar's menu titled `want`, or in
/// none.
fn lists_windows_in(w: &mut LjosWorld, want: Option<&str>) -> StepResult {
    w.each(|b| {
        let bar = shown_bar(b.platform()?)?;
        let got = bar.windows_menu().map(|i| bar.menus[i].title.as_str());
        if got == want {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system lists the windows in {got:?}, not {want:?}, of\n{bar}"
            )))
        }
    })
}

#[then("the system shows no menu bar")]
fn system_shows_no_menu_bar(w: &mut LjosWorld) -> StepResult {
    w.each(|b| match b.platform()?.system_menu_bar_shown()? {
        None => Ok(()),
        Some(bar) => Err(BackendError::Failed(format!(
            "the system shows the menu bar\n{bar}"
        ))),
    })
}

#[when(regex = r#"^the user chooses "([^"]+)" in the system's menu bar$"#)]
fn choose_in_system_menu_bar(w: &mut LjosWorld, path: String) -> StepResult {
    let parts: Vec<String> = path_of(&path).into_iter().map(str::to_owned).collect();
    w.each(|b| b.platform()?.choose_in_system_menu_bar(&parts))
}

#[when(regex = r#"^the user chooses "([^"]+)" in the system's application menu$"#)]
fn choose_in_application_menu(w: &mut LjosWorld, text: String) -> StepResult {
    w.each(|b| b.platform()?.choose_in_application_menu(&text))
}

// The system's toolbars (macOS's): what the application shows in its
// window's title bar and what the user chooses there.

#[given("the system shows toolbars of its own")]
fn system_toolbars(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.system_toolbars())
}

#[then("the system's toolbar is:")]
fn system_toolbar_is(w: &mut LjosWorld, step: &Step) -> StepResult {
    let want = super::docstring(step)?;
    w.each(|b| {
        let shown = b.platform()?.system_toolbars_shown()?;
        let [toolbar] = shown.as_slice() else {
            return Err(BackendError::Failed(format!(
                "the system shows {} toolbars, not one",
                shown.len()
            )));
        };
        let got = toolbar.to_string();
        if got.trim_matches('\n') == want.trim_matches('\n') {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system's toolbar is\n{got}not\n{want}"
            )))
        }
    })
}

#[then("the system shows no toolbar")]
fn system_shows_no_toolbar(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        let shown = b.platform()?.system_toolbars_shown()?;
        if shown.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the system shows the toolbars {shown:?}"
            )))
        }
    })
}

#[when(regex = r#"^the user chooses "([^"]+)" in the system's toolbar$"#)]
fn choose_in_system_toolbar(w: &mut LjosWorld, text: String) -> StepResult {
    w.each(|b| b.platform()?.choose_in_system_toolbar(&text))
}

// ------------------------------------------------------------ microphones

#[given(
    regex = r#"^the system has a microphone named "([^"]+)" that hears a ([0-9.]+) Hz tone at level ([0-9.]+)$"#
)]
fn system_has_microphone(w: &mut LjosWorld, name: String, hertz: f64, level: f32) -> StepResult {
    w.each(|b| b.platform()?.add_microphone(&name, hertz, level))
}

#[when(regex = r#"^the microphone "([^"]+)" is disconnected$"#)]
fn microphone_disconnected(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| b.platform()?.microphone_disconnected(&name))
}

#[when(regex = r#"^the program taps the microphone of "([^"]+)"$"#)]
fn program_taps_microphone(w: &mut LjosWorld, path: String) -> StepResult {
    w.each(|b| b.platform()?.tap_microphone(&path))
}

#[when("the program stops tapping the microphone")]
fn program_stops_tapping(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.stop_tapping_microphone())
}

#[when("the program's tap forgets what it heard")]
fn tap_forgets(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.forget_heard_sound())
}

/// The longest block a fake microphone hands over at once.
const HEARD_BLOCK_MS: u64 = 10;

#[then(regex = r#"^the program's tap has heard ([0-9]+) milliseconds of sound$"#)]
fn tap_heard_for(w: &mut LjosWorld, ms: u64) -> StepResult {
    w.each(|b| {
        let heard = b.platform()?.heard_sound()?;
        let lasted = match heard.sample_rate {
            0 => 0,
            rate => heard.frames * 1000 / u64::from(rate),
        };
        // A microphone hands its sound over in blocks, as a device does, so
        // what a tap has after N ms is N give or take one block: one may
        // still be on its way, or have begun before the tap forgot. None
        // at all is exact: a capture that goes on fails it. And some is
        // never none: the block's give does not let a tap that heard
        // nothing pass for one that heard a little.
        let close = match ms {
            0 => lasted == 0,
            _ => heard.frames > 0 && lasted.abs_diff(ms) <= HEARD_BLOCK_MS,
        };
        if close {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the tap heard {lasted} ms ({} frames at {} Hz), not {ms} ms \
                 give or take a {HEARD_BLOCK_MS} ms block",
                heard.frames, heard.sample_rate
            )))
        }
    })
}

#[then(regex = r#"^the loudest sound the program's tap has heard is ([0-9.]+)$"#)]
fn tap_heard_loudest(w: &mut LjosWorld, level: f32) -> StepResult {
    w.each(|b| {
        let heard = b.platform()?.heard_sound()?;
        // Within what a sine sampled at 48 kHz misses of its peak.
        if (heard.loudest - level).abs() <= 0.005 {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the loudest sample heard is {}, not {level}",
                heard.loudest
            )))
        }
    })
}

#[then(regex = r#"^the program's tap has heard a ([0-9.]+) Hz tone$"#)]
fn tap_heard_tone(w: &mut LjosWorld, hertz: f64) -> StepResult {
    w.each(|b| {
        let heard = b.platform()?.heard_sound()?;
        if heard.frames == 0 || heard.sample_rate == 0 {
            return Err(BackendError::Failed("the tap heard nothing".into()));
        }
        let seconds = heard.frames as f64 / f64::from(heard.sample_rate);
        let pitch = heard.cycles as f64 / seconds;
        // A cycle that has begun but not ended is counted or not.
        if (pitch - hertz).abs() <= 1.0 / seconds + 0.5 {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the tap heard about {pitch:.1} Hz, not {hertz} Hz"
            )))
        }
    })
}

#[then(regex = r#"^the microphone "([^"]+)" is (not )?capturing$"#)]
fn microphone_capturing(w: &mut LjosWorld, name: String, not: String) -> StepResult {
    let want = not.is_empty();
    w.each(|b| {
        let capturing = b.platform()?.microphones_capturing()?;
        let count = capturing.iter().filter(|n| **n == name).count();
        match (want, count) {
            (true, 1) | (false, 0) => Ok(()),
            _ => Err(BackendError::Failed(format!(
                "the microphone {name:?} has {count} captures; those running: {capturing:?}"
            ))),
        }
    })
}

// ------------------------------------------------- fake devices, a speaker

#[given("the system has Ljós's fake media devices")]
fn system_has_fake_devices(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.use_fake_media_devices())
}

#[given("the scenario listens to the system's speaker")]
fn system_has_speaker(w: &mut LjosWorld) -> StepResult {
    w.each(|b| b.platform()?.add_speaker())
}

/// How long a speaker step listens: five of a call's 20 ms packets.
const LISTEN_MS: u64 = 100;

#[then(regex = r#"^the speaker is playing sound at a level within ([0-9.]+) of ([0-9.]+)$"#)]
fn speaker_level(w: &mut LjosWorld, within: f64, level: f64) -> StepResult {
    w.each(|b| {
        let (rate, played) = b.platform()?.speaker_plays(LISTEN_MS)?;
        let heard = speaker_rms(&played);
        // Most of what was listened for: a call's sound comes in packets,
        // and one may still be on its way.
        let short = played.len() < (u64::from(rate) * LISTEN_MS / 1000 / 2) as usize;
        if !short && (heard - level).abs() <= within {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the speaker played {} ms at a level of {heard:.3}, not {LISTEN_MS} ms at {level} give or take {within}",
                played.len() as u64 * 1000 / u64::from(rate.max(1))
            )))
        }
    })
}

#[then(regex = r#"^the speaker is playing a ([0-9.]+) Hz tone$"#)]
fn speaker_tone(w: &mut LjosWorld, hertz: f64) -> StepResult {
    w.each(|b| {
        let (rate, played) = b.platform()?.speaker_plays(LISTEN_MS)?;
        if played.is_empty() {
            return Err(BackendError::Failed("the speaker played nothing".into()));
        }
        let seconds = played.len() as f64 / f64::from(rate);
        let cycles = played
            .windows(2)
            .filter(|p| p[0] < 0.0 && p[1] >= 0.0)
            .count();
        let pitch = cycles as f64 / seconds;
        // A cycle that has begun but not ended is counted or not.
        if (pitch - hertz).abs() <= 1.0 / seconds + 0.5 {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the speaker played about {pitch:.1} Hz, not {hertz} Hz"
            )))
        }
    })
}

#[then("the speaker is playing nothing")]
fn speaker_silent(w: &mut LjosWorld) -> StepResult {
    w.each(|b| {
        let (rate, played) = b.platform()?.speaker_plays(LISTEN_MS)?;
        if played.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the speaker played {} ms at a level of {:.3}",
                played.len() as u64 * 1000 / u64::from(rate.max(1)),
                speaker_rms(&played)
            )))
        }
    })
}

/// The root mean square of `samples`; 0 for none.
fn speaker_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
}

#[then(
    regex = r#"^the program cannot tap the microphone of "([^"]+)" without the microphone permission$"#
)]
fn program_cannot_tap(w: &mut LjosWorld, path: String) -> StepResult {
    w.each(|b| match b.platform()?.tap_microphone(&path) {
        Err(BackendError::Failed(why)) if why.contains("permission") => Ok(()),
        Err(other) => Err(other),
        Ok(()) => Err(BackendError::Failed(
            "the program tapped the microphone without its permission".into(),
        )),
    })
}
