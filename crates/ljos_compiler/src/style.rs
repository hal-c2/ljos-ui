//! The Controls style a program gets when it is started, as Qt chooses it
//! at run time from the environment, a configuration file and the platform.

use std::sync::{PoisonError, RwLock};

use ljos_front::project::ControlsStyle;

/// The styles of a crate of further styles the program links
/// (`ljos_styles`), by Qt's names: a platform's own default is chosen only
/// when the program has it ([`platform_style_among`]).
static LINKED_STYLES: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());

/// Tells the choice of a platform's default style that the program has
/// these styles (Qt's names, `iOS`, `Windows`), as a crate of further
/// styles brings them. A program that links `ljos_styles` calls this with
/// its `style_names()` before it compiles, so a program that chooses no
/// style gets the platform's as Qt would; without it the fallback stays.
// DECISION: process-wide, as the platform is: the styles a program links
// do not change while it runs, and every caller of `controls_style` (the
// project loader among them) then agrees without each being handed them.
pub fn add_linked_styles(names: impl IntoIterator<Item = &'static str>) {
    let mut linked = LINKED_STYLES
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    for name in names {
        if !linked.contains(&name) {
            linked.push(name);
        }
    }
}

fn is_linked(name: &str) -> bool {
    LINKED_STYLES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&name)
}

/// The style Qt's run-time selection gives a program started with these
/// variables on this system: `QT_QUICK_CONTROLS_STYLE`, else `Style` of
/// the `[Controls]` group of the file `QT_QUICK_CONTROLS_CONF` names, else
/// the [platform's](platform_style); the fallback style from
/// `QT_QUICK_CONTROLS_FALLBACK_STYLE` or `FallbackStyle` likewise. A
/// `qtquickcontrols2.conf` beside the files is not read, as `qml` does
/// not read it. A `-style` on the program's command line is the caller's
/// to put first.
pub fn controls_style(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<ControlsStyle> {
    controls_style_on(std::env::consts::OS, var, read)
}

/// The style a program that chooses none has on `os` (as
/// `std::env::consts::OS` names it) with only the styles `ljos_controls`
/// has: Fusion on Linux, Material on Android, as Qt documents them. `None`
/// is Basic, which is also where Qt's default is a style only `ljos_styles`
/// has (Windows, iOS, macOS: `ljos_controls`' macOS draws only `Button`).
/// [`platform_style_among`] chooses with those too.
// DECISION: the platform is that of the machine that compiles; a program
// compiled for another names its style.
pub fn platform_style(os: &str) -> Option<&'static str> {
    match os {
        "linux" => Some("Fusion"),
        "android" => Some("Material"),
        _ => None,
    }
}

/// The default style Qt's docs give `os`
/// (<https://doc.qt.io/qt-6/qtquickcontrols-styles.html>): Fusion on
/// Linux, Material on Android, iOS on iOS, macOS on macOS, Windows on
/// Windows; `None` is Basic, every other platform's.
// DECISION: Windows on Windows, as the docs' table has it, though
// FluentWinUI3 is the style designed for Windows 11: the style is chosen
// as the program compiles, for the platform, not for a release of it.
pub fn qt_platform_style(os: &str) -> Option<&'static str> {
    match os {
        "linux" => Some("Fusion"),
        "android" => Some("Material"),
        "ios" => Some("iOS"),
        "macos" => Some("macOS"),
        "windows" => Some("Windows"),
        _ => None,
    }
}

/// The style a program that chooses none has on `os`: Qt's default there
/// ([`qt_platform_style`]) when `has` says the program has it, else the
/// one it has without further styles ([`platform_style`]).
pub fn platform_style_among(os: &str, has: impl Fn(&str) -> bool) -> Option<&'static str> {
    match qt_platform_style(os) {
        Some(style) if has(style) => Some(style),
        _ => platform_style(os),
    }
}

/// [`controls_style`] as it chooses on `os`.
pub fn controls_style_on(
    os: &str,
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<ControlsStyle> {
    let conf = var("QT_QUICK_CONTROLS_CONF").and_then(|path| read(&path));
    let given =
        |value: Option<String>| value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let from_conf = |key: &str| given(conf.as_deref().and_then(|text| ini_value(text, key)));
    let name = given(var("QT_QUICK_CONTROLS_STYLE"))
        .or_else(|| from_conf("Style"))
        .or_else(|| platform_style_among(os, is_linked).map(str::to_owned))?;
    let fallback =
        given(var("QT_QUICK_CONTROLS_FALLBACK_STYLE")).or_else(|| from_conf("FallbackStyle"));
    Some(ControlsStyle { name, fallback })
}

/// The names a `+name` directory is chosen by, the first before the others:
/// the running style, then the platform's names as `QFileSelector` documents
/// them.
// DECISION: the platform is that of the machine that compiles, as for
// `platform_style`. Locale selectors are not among them: the language can
// change while a program runs, and the file is chosen once, as it compiles.
pub fn selectors(style: Option<&ControlsStyle>) -> Vec<String> {
    let platform: &[&str] = match std::env::consts::OS {
        "linux" => &["linux", "unix"],
        "android" => &["android", "linux", "unix"],
        "macos" => &["macos", "osx", "darwin", "unix"],
        "ios" => &["ios", "darwin", "unix"],
        "windows" => &["windows"],
        _ => &[],
    };
    style
        .map(|style| style.name.clone())
        .into_iter()
        .chain(platform.iter().map(|name| (*name).to_owned()))
        .collect()
}

/// The value of `key` in the `[Controls]` group of an INI text.
fn ini_value(text: &str, key: &str) -> Option<String> {
    let mut in_controls = false;
    for line in text.lines().map(str::trim) {
        if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_controls = group.trim() == "Controls";
        } else if in_controls
            && let Some((k, v)) = line.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim().trim_matches('"').to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(vars: &[(&str, &str)], conf: &str) -> Option<ControlsStyle> {
        let var = |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        };
        // A platform whose default is Basic, so that what is not chosen
        // reads as `None`.
        controls_style_on("macos", var, |_| Some(conf.to_owned()))
    }

    fn named(name: &str, fallback: Option<&str>) -> Option<ControlsStyle> {
        Some(ControlsStyle {
            name: name.to_owned(),
            fallback: fallback.map(str::to_owned),
        })
    }

    /// The order Qt documents and qml6 shows: the variable, then the file.
    #[test]
    fn the_variable_comes_before_the_configuration_file() {
        let conf = "[Controls]\nStyle=Kit\nFallbackStyle=Material\n\n[Material]\nTheme=Dark\n";
        assert_eq!(style(&[], conf), None);
        let file = ("QT_QUICK_CONTROLS_CONF", "x.conf");
        assert_eq!(style(&[file], conf), named("Kit", Some("Material")));
        assert_eq!(
            style(&[file, ("QT_QUICK_CONTROLS_STYLE", "Basic")], conf),
            named("Basic", Some("Material"))
        );
        assert_eq!(
            style(
                &[
                    ("QT_QUICK_CONTROLS_STYLE", "Kit"),
                    ("QT_QUICK_CONTROLS_FALLBACK_STYLE", "Fusion")
                ],
                ""
            ),
            named("Kit", Some("Fusion"))
        );
        // Another group's `Style` is not the controls'.
        assert_eq!(style(&[file], "[Other]\nStyle=Kit\n"), None);
        assert_eq!(style(&[("QT_QUICK_CONTROLS_STYLE", " ")], ""), None);
    }

    /// Qt's default of each platform, behind every choice a program makes.
    #[test]
    fn a_program_that_chooses_nothing_has_its_platforms_style() {
        let none = |_: &str| None;
        let on = |os| controls_style_on(os, none, none);
        assert_eq!(on("linux"), named("Fusion", None));
        assert_eq!(on("android"), named("Material", None));
        for os in ["macos", "windows", "ios", "freebsd"] {
            assert_eq!(on(os), None, "{os}");
        }
        let var = |name: &str| (name == "QT_QUICK_CONTROLS_STYLE").then(|| "Basic".to_owned());
        assert_eq!(controls_style_on("linux", var, none), named("Basic", None));
        let var = |name: &str| (name == "QT_QUICK_CONTROLS_CONF").then(|| "x.conf".to_owned());
        let read = |_: &str| Some("[Controls]\nStyle=Universal\n".to_owned());
        assert_eq!(
            controls_style_on("linux", var, read),
            named("Universal", None)
        );
    }

    /// With `ljos_styles`' styles linked, each platform has the default Qt
    /// documents for it; a style not linked leaves today's fallback.
    #[test]
    fn a_linked_style_is_the_platforms_default_where_qt_makes_it_so() {
        let all = |_: &str| true;
        assert_eq!(platform_style_among("ios", all), Some("iOS"));
        assert_eq!(platform_style_among("macos", all), Some("macOS"));
        assert_eq!(platform_style_among("windows", all), Some("Windows"));
        assert_eq!(platform_style_among("linux", all), Some("Fusion"));
        assert_eq!(platform_style_among("android", all), Some("Material"));
        assert_eq!(platform_style_among("freebsd", all), None);
        let only_material = |s: &str| s == "Material";
        assert_eq!(platform_style_among("ios", only_material), None);
        assert_eq!(platform_style_among("windows", only_material), None);
        assert_eq!(platform_style_among("linux", only_material), Some("Fusion"));
    }
}
