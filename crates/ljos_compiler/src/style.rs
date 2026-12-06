//! The Controls style a program gets when it is started, as Qt chooses it
//! at run time from the environment, a configuration file and the platform.

use std::path::{Path, PathBuf};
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
/// `qtquickcontrols2.conf` beside the files is not read here, as `qml`
/// does not read it; a program's build and `ljos run` read it
/// ([`built_controls_style`], [`conf_file`]). A `-style` on the program's
/// command line is the caller's to put first.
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

/// The name of the configuration file a Qt program's build compiles in
/// beside its QML, which its run time reads when `QT_QUICK_CONTROLS_CONF`
/// names none.
pub const CONF_FILE: &str = "qtquickcontrols2.conf";

/// The program's own [`CONF_FILE`]: in the directory of its main file
/// `main` (a key from a root, as `Main` or `app/Main`), else at a root,
/// the first root first. `None` when none of them has one.
pub fn app_conf(roots: &[&Path], main: &str) -> Option<PathBuf> {
    roots
        .iter()
        .flat_map(|root| {
            // No main file names no directory of its own: the root's.
            let beside_main = (!main.is_empty())
                .then(|| root.join(main))
                .and_then(|file| file.parent().map(|dir| dir.join(CONF_FILE)));
            beside_main.into_iter().chain([root.join(CONF_FILE)])
        })
        .find(|path| path.is_file())
}

/// The configuration file a program reads its controls' settings from as
/// it starts, as a path: the one `QT_QUICK_CONTROLS_CONF` names, else the
/// program's own (`app_conf`, [`app_conf`] finds it), as a Qt program
/// reads the one its build compiles in at `:/qtquickcontrols2.conf`
/// unless the variable names another. An empty variable names none, as
/// an unset one. Its `[Controls]` group chooses the style
/// ([`built_controls_style`]) and each style's own group its settings
/// (`[Material]`'s theme and colours), so a build and `ljos run` that both
/// ask this read the same file.
pub fn conf_file(var: impl Fn(&str) -> Option<String>, app_conf: Option<&Path>) -> Option<String> {
    var("QT_QUICK_CONTROLS_CONF")
        .filter(|path| !path.is_empty())
        .or_else(|| app_conf.map(|path| path.to_string_lossy().into_owned()))
}

/// The style a program built from its files starts with, as a Qt build
/// of it would: [`controls_style`], with the file [`conf_file`] gives
/// read as the one `QT_QUICK_CONTROLS_CONF` names. So the variable comes
/// first, then the file the variable names, then the program's own file,
/// then the platform's style.
// DECISION: `ljos run` reads the program's file too (#1028): it runs a
// program from its files as its build would, and a build compiles the
// file in, as a Qt build puts it at `:/qtquickcontrols2.conf`. Only
// `controls_style` alone, for a caller that knows no program, reads none.
pub fn built_controls_style(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    app_conf: Option<&Path>,
) -> Option<ControlsStyle> {
    built_controls_style_on(std::env::consts::OS, var, read, app_conf)
}

/// [`built_controls_style`] as it chooses on `os`.
pub fn built_controls_style_on(
    os: &str,
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    app_conf: Option<&Path>,
) -> Option<ControlsStyle> {
    let conf = conf_file(&var, app_conf);
    let var = |name: &str| match name {
        "QT_QUICK_CONTROLS_CONF" => conf.clone(),
        _ => var(name),
    };
    controls_style_on(os, var, read)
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

    /// A build reads the program's own file after the variables, before
    /// the platform's style.
    #[test]
    fn a_build_reads_the_programs_file_after_the_variables() {
        let app = Path::new("app/qtquickcontrols2.conf");
        let read = |path: &str| match path {
            "app/qtquickcontrols2.conf" => {
                Some("[Controls]\nStyle=Material\nFallbackStyle=Fusion\n".to_owned())
            }
            "env.conf" => Some("[Controls]\nStyle=Universal\n".to_owned()),
            _ => None,
        };
        let none = |_: &str| None;
        assert_eq!(
            built_controls_style_on("linux", none, read, Some(app)),
            named("Material", Some("Fusion"))
        );
        assert_eq!(
            built_controls_style_on("linux", none, read, None),
            named("Fusion", None)
        );
        let conf = |name: &str| (name == "QT_QUICK_CONTROLS_CONF").then(|| "env.conf".to_owned());
        assert_eq!(
            built_controls_style_on("linux", conf, read, Some(app)),
            named("Universal", None)
        );
        let style = |name: &str| (name == "QT_QUICK_CONTROLS_STYLE").then(|| "Basic".to_owned());
        assert_eq!(
            built_controls_style_on("linux", style, read, Some(app)),
            named("Basic", Some("Fusion"))
        );
        // An empty variable names no file, as an unset one.
        let empty = |name: &str| (name == "QT_QUICK_CONTROLS_CONF").then(String::new);
        assert_eq!(
            built_controls_style_on("linux", empty, read, Some(app)),
            named("Material", Some("Fusion"))
        );
    }

    /// The file a program reads: the variable's, else its own; an empty
    /// variable names none.
    #[test]
    fn the_file_a_program_reads_is_the_variables_else_its_own() {
        let own = Path::new("app/qtquickcontrols2.conf");
        let none = |_: &str| None;
        assert_eq!(conf_file(none, None), None);
        assert_eq!(
            conf_file(none, Some(own)).as_deref(),
            Some("app/qtquickcontrols2.conf")
        );
        let named = |name: &str| (name == "QT_QUICK_CONTROLS_CONF").then(|| "env.conf".to_owned());
        assert_eq!(conf_file(named, Some(own)).as_deref(), Some("env.conf"));
        let empty = |name: &str| (name == "QT_QUICK_CONTROLS_CONF").then(String::new);
        assert_eq!(
            conf_file(empty, Some(own)).as_deref(),
            Some("app/qtquickcontrols2.conf")
        );
        assert_eq!(conf_file(empty, None), None);
    }

    /// The program's file is the one beside its main file, else at a root.
    #[test]
    fn the_programs_file_is_found_beside_its_main_file_or_at_a_root() {
        let dir = tempfile::tempdir().unwrap();
        let (first, second) = (dir.path().join("first"), dir.path().join("second"));
        std::fs::create_dir_all(first.join("app")).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let roots = [first.as_path(), second.as_path()];
        assert_eq!(app_conf(&roots, "Main"), None);
        std::fs::write(second.join(CONF_FILE), "").unwrap();
        assert_eq!(app_conf(&roots, "Main"), Some(second.join(CONF_FILE)));
        std::fs::write(first.join(CONF_FILE), "").unwrap();
        assert_eq!(app_conf(&roots, "Main"), Some(first.join(CONF_FILE)));
        assert_eq!(app_conf(&roots, ""), Some(first.join(CONF_FILE)));
        std::fs::write(first.join("app").join(CONF_FILE), "").unwrap();
        assert_eq!(
            app_conf(&roots, "app/Main"),
            Some(first.join("app").join(CONF_FILE))
        );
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
