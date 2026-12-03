//! The font a style gives its controls: Material's and Universal's are a
//! little larger than Basic's, and some controls have another size or
//! weight of it. The values are what Qt 6.11 reports for a control nobody
//! gave a font (`features/controls/style-font.feature`). Ljós's own style
//! takes its sizes from its `Theme` singleton
//! (`features/controls/ljos-style-font.feature`).
//!
//! The style of an object is the style whose file its type is, else the
//! style of the control above it: a style holds only the controls it draws
//! differently and has Basic's files for the rest, and those files are the
//! same types in every style. Basic and Fusion have no font of their own.
//!
//! [`crate::inherit`] starts from this font and lays over it only the
//! attributes an author set above, as Qt's controls do.

use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::{Engine, Font, ObjectId, PropIndex};

/// A style that has a font of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    Material,
    Universal,
    /// Ljós's own (`Ljos.Controls`). Its sizes are its theme's, so that
    /// they are the style's and not the author's: a style file that bound
    /// `font.pixelSize` itself would keep every size an author set on a
    /// pane or a popup from the controls inside.
    Ljos,
    /// A dialect module of `ljos_styles` (`Ljos.Controls.Material`):
    /// Ljós's own sizes and weights, from the style's theme singleton
    /// (`MaterialTheme`) in place of `Theme`, which has the same
    /// `fontSize` and `fontSizeSmall`.
    Themed {
        module: &'static str,
        singleton: &'static str,
    },
}

/// The built-in style files, by their key: the style each is a file of,
/// `None` for Basic's.
#[derive(Default)]
struct StyleTypes(RefCell<HashMap<String, Option<Look>>>);

/// Notes that the file `key` is one of a built-in style in `directory`.
/// A style the match does not name (iOS, Windows) has no font of its
/// own here and takes the application's.
pub(crate) fn remember(engine: &Engine, key: &str, directory: &str) {
    let look = match directory {
        crate::style::MATERIAL => Some(Look::Material),
        crate::style::UNIVERSAL => Some(Look::Universal),
        crate::ljos_style::DIRECTORY => Some(Look::Ljos),
        _ => None,
    };
    note(engine, key, look);
}

/// Notes that the file `key` is one of a dialect module whose sizes are
/// those of the singleton `singleton` of `module`.
pub(crate) fn remember_themed(
    engine: &Engine,
    key: &str,
    module: &'static str,
    singleton: &'static str,
) {
    note(engine, key, Some(Look::Themed { module, singleton }));
}

fn note(engine: &Engine, key: &str, look: Option<Look>) {
    engine
        .extension::<StyleTypes>()
        .0
        .borrow_mut()
        .insert(key.to_owned(), look);
}

/// The controls whose font differs from the style's own, nearest type
/// first: a `CheckDelegate` is not an `ItemDelegate` here.
const NAMED: &[&str] = &[
    "DayOfWeekRow",
    "WeekNumberColumn",
    "ToolTip",
    "SplitButton",
    "CheckDelegate",
    "RadioDelegate",
    "SwitchDelegate",
    "SwipeDelegate",
    "ItemDelegate",
    "MenuBarItem",
    "MenuItem",
    "MenuBar",
    "TextField",
    "TextArea",
    "ComboBox",
    "SpinBox",
    "RoundButton",
    "DelayButton",
    "ToolButton",
    "TabButton",
    "Button",
    "TabBar",
    "ToolBar",
    "ToolSeparator",
    "GroupBox",
];

/// What an object's type says of its font: the style whose file it is,
/// if any, and the nearest of [`NAMED`] it is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Scope {
    pub look: Option<Look>,
    pub name: Option<&'static str>,
}

/// The [`Scope`] of `obj`'s type.
pub(crate) fn scope_of(engine: &Engine, obj: ObjectId) -> Scope {
    let mut scope = Scope::default();
    let types = engine.extension::<StyleTypes>();
    let types = types.0.borrow();
    if types.is_empty() {
        return scope;
    }
    let mut cur = engine.meta_of(obj);
    let mut found = None;
    while let Some(meta) = cur {
        let known = engine
            .library_key_of(&meta)
            .and_then(|key| types.get(key.as_str()));
        if scope.look.is_none()
            && let Some(Some(look)) = known
        {
            scope.look = Some(*look);
        }
        // An application's own type of the same name is not the control.
        if found.is_none() && (known.is_some() || meta.native.is_some()) {
            found = NAMED.iter().find(|n| meta.name.as_str() == **n).copied();
        }
        if scope.look.is_some() && found.is_some() {
            break;
        }
        cur = meta.base.clone();
    }
    scope.name = found;
    scope
}

/// The font `look` gives a control that is the type `name` (tracked: for
/// Ljós's style, its theme's sizes).
pub(crate) fn font(engine: &Engine, look: Look, name: Option<&str>) -> Font {
    let mut f = Font::default();
    // Point sizes: Qt reports both units, and a size in points follows the
    // display's density as the style's does.
    let (points, weight) = match (look, name.unwrap_or("")) {
        (
            Look::Material,
            "CheckDelegate" | "RadioDelegate" | "SwitchDelegate" | "SwipeDelegate" | "MenuBarItem"
            | "MenuItem" | "MenuBar" | "TextField" | "TextArea" | "ComboBox" | "SpinBox",
        ) => (12.0, 400),
        (
            Look::Material,
            "ItemDelegate" | "RoundButton" | "DelayButton" | "ToolButton" | "TabButton" | "Button"
            | "TabBar" | "ToolBar" | "ToolSeparator",
        ) => (10.5, 500),
        (Look::Material, _) => (10.5, 400),
        (Look::Universal, "TabButton" | "TabBar") => (18.0, 300),
        (Look::Universal, "GroupBox") => (11.25, 600),
        (Look::Universal, _) => (11.25, 400),
        (Look::Ljos, name) => {
            return ljos_font(engine, f, name, crate::ljos_style::MODULE, "Theme");
        }
        (Look::Themed { module, singleton }, name) => {
            return ljos_font(engine, f, name, module, singleton);
        }
    };
    f.point_size = points;
    f.pixel_size = -1;
    f.weight = weight;
    f
}

/// Where each theme keeps its type sizes, found once: a theme is one
/// object for the engine. By the theme's module.
#[derive(Default)]
struct ThemeSizes(RefCell<HashMap<&'static str, (ObjectId, PropIndex, PropIndex)>>);

fn theme_sizes(
    engine: &Engine,
    module: &'static str,
    singleton: &'static str,
) -> Option<(ObjectId, PropIndex, PropIndex)> {
    let cache = engine.extension::<ThemeSizes>();
    let cached = cache.0.borrow().get(module).copied();
    if let Some(found) = cached.filter(|(t, ..)| engine.is_alive(*t)) {
        return Some(found);
    }
    let found = engine.untrack(|| {
        let theme = engine.singleton_by_name(module, singleton)?;
        Some((
            theme,
            engine.find_property(theme, "fontSize")?,
            engine.find_property(theme, "fontSizeSmall")?,
        ))
    });
    match found {
        Some(found) => cache.0.borrow_mut().insert(module, found),
        None => cache.0.borrow_mut().remove(module),
    };
    found
}

/// Ljós's style, and a dialect module's: the theme's size, its small size
/// for the headings of a calendar, a tool tip and a tab, and a medium
/// weight for a button.
fn ljos_font(
    engine: &Engine,
    mut f: Font,
    name: &str,
    module: &'static str,
    singleton: &'static str,
) -> Font {
    let small = matches!(
        name,
        "DayOfWeekRow" | "WeekNumberColumn" | "ToolTip" | "TabButton"
    );
    if let Some((theme, size, small_size)) = theme_sizes(engine, module, singleton) {
        let px = engine.read(theme, if small { small_size } else { size });
        let px = px.to_number();
        if px.is_finite() && px > 0.0 {
            f.pixel_size = px as i32;
            f.point_size = -1.0;
        }
    }
    if matches!(
        name,
        "Button"
            | "DelayButton"
            | "RoundButton"
            | "SplitButton"
            | "ComboBox"
            | "ToolButton"
            | "MenuBarItem"
    ) {
        f.weight = 500;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_fields_are_larger_than_its_buttons() {
        let engine = Engine::new();
        let field = font(&engine, Look::Material, Some("TextField"));
        let button = font(&engine, Look::Material, Some("Button"));
        assert_eq!((field.point_size, field.weight), (12.0, 400));
        assert_eq!((button.point_size, button.weight), (10.5, 500));
        assert_eq!(font(&engine, Look::Universal, None).point_size, 11.25);
    }
}
