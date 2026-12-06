//! What a shaken build carries of the controls' styles
//! (docs/research/14-tree-shaking.md §6.4, step S4).
//!
//! A program's style is chosen as its QML compiles: a file that imports
//! `QtQuick.Controls` names the controls of one style
//! (`QtQuick.Controls.Basic.Button`). So a shaken build carries that
//! style and its fallback, and of them only the files its QML reaches,
//! in two packs of its own beside its QML's: `style.pack` of
//! `ljos_controls`' files and `styles.pack` of `ljos_styles`'. The
//! program's `modules.rs` embeds those, and names neither crate's whole
//! pack, so the linker leaves both out of its binary.
//!
//! The files are taken from the packs of the build script's own
//! `ljos_controls` and `ljos_styles`: a program that turns a style on
//! (`styles-material`) turns it on in its `[build-dependencies]` `ljos`
//! too, or its build carries none of that style's files.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use ljos_compiler::reach::Reach;
use ljos_front::project::ControlsStyle;

use super::BuildError;

/// The pack of `ljos_controls`' style files a shaken build writes beside
/// its QML's.
pub const STYLE_PACK: &str = "style.pack";
/// The pack of `ljos_styles`' files a shaken build writes beside its QML's.
pub const STYLES_PACK: &str = "styles.pack";

/// Every built-in style's fallback: a style without a file of a control
/// draws Basic's.
const BASIC: &str = "Basic";

/// The style a program's QML was compiled for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Style {
    /// As Qt names it: `Basic`, `Material`.
    pub name: String,
    /// The style it draws a control with when it has no file of it: the
    /// one the configuration names, else Basic; none for Basic itself.
    pub fallback: Option<String>,
}

/// What a build carries of the controls' styles.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Carried {
    /// Every style, whole: a build that does not shake, a malleable one
    /// among them, whose users may restyle it as it runs.
    Every,
    /// What a shaken build carries.
    Reached {
        /// The style its QML was compiled for; none when its QML names
        /// none of `QtQuick.Controls`' modules (a program in Ljós's
        /// dialect).
        style: Option<Style>,
        /// The styles it carries files of: `style`, its fallback, then
        /// those it was told to keep.
        styles: Vec<String>,
        /// The keys of the style files it carries
        /// (`QtQuick/Controls/Basic/Button`), sorted.
        files: BTreeSet<String>,
    },
}

impl Carried {
    /// The line a build's report says the style in: `style: Basic`,
    /// `style: Material, falling back to Basic`, `style: none`, or
    /// `carries every style`.
    pub fn style_line(&self) -> String {
        match self {
            Carried::Every => "carries every style".to_owned(),
            Carried::Reached { style: None, .. } => "style: none".to_owned(),
            Carried::Reached {
                style: Some(style), ..
            } => match &style.fallback {
                Some(fallback) => format!("style: {}, falling back to {fallback}", style.name),
                None => format!("style: {}", style.name),
            },
        }
    }

    /// The line a build's report lists the style files it carries in:
    /// `carries QtQuick/Controls/Basic/Button, …`.
    pub fn files_line(&self) -> String {
        match self {
            Carried::Every => "carries every style".to_owned(),
            Carried::Reached { files, .. } if files.is_empty() => {
                "carries no style files".to_owned()
            }
            Carried::Reached { files, .. } => {
                let files: Vec<&str> = files.iter().map(String::as_str).collect();
                format!("carries {}", files.join(", "))
            }
        }
    }
}

impl fmt::Display for Carried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.style_line())?;
        f.write_str(&self.files_line())
    }
}

/// The style `reach`'s QML was compiled for, `chosen` the one its compile
/// chose ([`Options::controls_style`](super::Options::controls_style)):
/// none when it names none of `QtQuick.Controls`' modules. A module's
/// `impl` is no style: Ljós's own controls are built on
/// `QtQuick.Controls.impl` and draw in none of Qt's.
pub fn style_of(reach: &Reach, chosen: Option<ControlsStyle>) -> Option<Style> {
    let names_controls = reach.modules.keys().any(|module| {
        module == "QtQuick.Controls"
            || module
                .strip_prefix("QtQuick.Controls.")
                .is_some_and(|rest| rest != "impl" && !rest.ends_with(".impl"))
    });
    if !names_controls {
        return None;
    }
    let name = chosen
        .as_ref()
        .map_or_else(|| BASIC.to_owned(), |style| style.name.clone());
    // A program that imports one style by name (`QtQuick.Controls.Universal`)
    // and not the one the variables choose draws in the one it imports,
    // whatever they say. One that imports several draws each control in
    // whichever its file imports, which no single name says: the chosen
    // style stays the recorded one, and every style reached is carried
    // ([`with_carried`]).
    let styles_reached = || {
        reach
            .modules
            .keys()
            .filter_map(|module| module.strip_prefix("QtQuick.Controls."))
            .filter(|rest| !rest.contains('.') && *rest != "impl")
    };
    let mut imported = styles_reached();
    if let (Some(imported), None) = (imported.next(), imported.next())
        && imported != name
    {
        return Some(Style {
            name: imported.to_owned(),
            fallback: (imported != BASIC).then(|| BASIC.to_owned()),
        });
    }
    let fallback = chosen
        .and_then(|style| style.fallback)
        .or_else(|| (name != BASIC).then(|| BASIC.to_owned()));
    Some(Style { name, fallback })
}

/// The styles a build of `style` carries files of: it, its fallback, then
/// `kept`, each once.
pub fn styles_of(style: Option<&Style>, kept: &[String]) -> Vec<String> {
    let mut styles: Vec<String> = Vec::new();
    let named = style
        .into_iter()
        .flat_map(|style| std::iter::once(&style.name).chain(&style.fallback));
    for name in named.chain(kept) {
        if !styles.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            styles.push(name.clone());
        }
    }
    styles
}

/// `styles`, then each style a carried file of `files` is under
/// (`QtQuick/Controls/<Style>/…`), each once: a program that imports a
/// style by name draws in it whatever the variables say, so a run started
/// with that style finds it carried.
pub fn with_carried(mut styles: Vec<String>, files: &BTreeSet<String>) -> Vec<String> {
    for file in files {
        let Some((name, _)) = file
            .strip_prefix("QtQuick/Controls/")
            .and_then(|rest| rest.split_once('/'))
        else {
            continue;
        };
        if name != "impl" && !styles.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            styles.push(name.to_owned());
        }
    }
    styles
}

/// The keys of every style file this build's controls and styles have,
/// `ljos_controls`' then `ljos_styles`': what a keep pattern
/// (`QtQuick/Controls/Universal/*`) may name besides types and the
/// program's files.
pub fn keys() -> Vec<String> {
    let controls =
        ljos_controls::style_kit::pack_entries(ljos_controls::style_kit::embedded_pack());
    let styles = ljos_controls::style_kit::pack_entries(ljos_styles::pack());
    controls
        .into_iter()
        .chain(styles)
        .map(|(key, _)| key.to_owned())
        .collect()
}

/// The pack of the files of `pack` whose keys `files` has, in `pack`'s
/// order.
pub fn filter(pack: &[u8], files: &BTreeSet<String>) -> Vec<u8> {
    let entries = ljos_controls::style_kit::pack_entries(pack);
    ljos_controls::style_kit::write_pack(
        entries.into_iter().filter(|(key, _)| files.contains(*key)),
    )
}

/// Where a shaken build's two packs are, which its `modules.rs` embeds.
#[derive(Clone, Debug)]
pub(crate) struct Packs {
    pub style: Option<Style>,
    pub styles: Vec<String>,
    /// `style.pack`, `ljos_controls`' files, absolute: `modules.rs` is
    /// included from wherever the program keeps it.
    pub controls: PathBuf,
    /// `styles.pack`, `ljos_styles`' files, absolute.
    pub styles_pack: PathBuf,
}

/// Where the style pack `name` ([`STYLE_PACK`], [`STYLES_PACK`]) of the
/// QML pack `pack` is written: beside it, as `style.pack` beside
/// `qml.pack` and `app.style.pack` beside `app.pack`, so that two packs
/// built into one directory keep their own, as their `modules.rs` do.
pub fn pack_path(pack: &Path, name: &str) -> PathBuf {
    if pack.file_name().is_some_and(|file| file == "qml.pack") {
        return pack.with_file_name(name);
    }
    let mut file = pack.file_stem().unwrap_or_default().to_os_string();
    file.push(".");
    file.push(name);
    pack.with_file_name(file)
}

/// Writes the two packs of the style files of `files` beside `out`.
pub(crate) fn write_packs(
    out: &Path,
    style: Option<Style>,
    styles: Vec<String>,
    files: &BTreeSet<String>,
) -> Result<Packs, BuildError> {
    let write = |name: &str, pack: Vec<u8>| -> Result<PathBuf, BuildError> {
        let path = pack_path(out, name);
        std::fs::write(&path, pack).map_err(|source| BuildError::Write {
            path: path.clone(),
            source,
        })?;
        std::path::absolute(&path).map_err(|source| BuildError::Write { path, source })
    };
    let controls = write(
        STYLE_PACK,
        filter(ljos_controls::style_kit::embedded_pack(), files),
    )?;
    let styles_pack = write(STYLES_PACK, filter(ljos_styles::pack(), files))?;
    Ok(Packs {
        style,
        styles,
        controls,
        styles_pack,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reaching(modules: &[&str]) -> Reach {
        let mut reach = Reach::default();
        for module in modules {
            reach
                .modules
                .entry((*module).to_owned())
                .or_default()
                .insert("Button".to_owned());
        }
        reach
    }

    /// The style a compile with these variables chose.
    fn chose(
        var: impl Fn(&str) -> Option<String>,
        read: impl Fn(&str) -> Option<String>,
    ) -> Option<ControlsStyle> {
        ljos_compiler::controls_style(var, read)
    }

    fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            set.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn the_style_is_the_one_the_compile_chose_with_its_fallback() {
        // A plain `import QtQuick.Controls` reaches the controls of the
        // style the compile chose (`QtQuick.Controls.Material.Button`):
        // each case's style is among these.
        let reach = reaching(&[
            "QtQuick",
            "QtQuick.Controls.Basic",
            "QtQuick.Controls.Material",
            "QtQuick.Controls.Kit",
        ]);
        let basic = style_of(
            &reach,
            chose(vars(&[("QT_QUICK_CONTROLS_STYLE", "Basic")]), |_| None),
        )
        .unwrap();
        assert_eq!(basic.name, "Basic");
        assert_eq!(basic.fallback, None);
        let conf = "[Controls]\nStyle=Material\n";
        let material = style_of(
            &reach,
            chose(vars(&[("QT_QUICK_CONTROLS_CONF", "x.conf")]), |_| {
                Some(conf.to_owned())
            }),
        )
        .unwrap();
        assert_eq!(material.name, "Material");
        assert_eq!(material.fallback.as_deref(), Some("Basic"));
        let chosen = style_of(
            &reach,
            chose(
                vars(&[
                    ("QT_QUICK_CONTROLS_STYLE", "Kit"),
                    ("QT_QUICK_CONTROLS_FALLBACK_STYLE", "Fusion"),
                ]),
                |_| None,
            ),
        )
        .unwrap();
        assert_eq!(chosen.fallback.as_deref(), Some("Fusion"));
    }

    #[test]
    fn qml_that_names_no_style_has_none() {
        let style = chose(vars(&[("QT_QUICK_CONTROLS_STYLE", "Basic")]), |_| None);
        assert_eq!(style_of(&reaching(&["QtQuick"]), style.clone()), None);
        // Ljós's dialect, and the helpers its controls are built on.
        let dialect = reaching(&["Ljos.Ui", "Ljos.Controls", "QtQuick.Controls.impl"]);
        assert_eq!(style_of(&dialect, style.clone()), None);
        let basic_impl = reaching(&["QtQuick.Controls.Basic.impl"]);
        assert_eq!(style_of(&basic_impl, style), None);
    }

    #[test]
    fn the_lines_say_the_style_and_the_files() {
        let reached = |style: Option<Style>, files: &[&str]| Carried::Reached {
            styles: styles_of(style.as_ref(), &[]),
            style,
            files: files.iter().map(|f| (*f).to_owned()).collect(),
        };
        let basic = Style {
            name: "Basic".to_owned(),
            fallback: None,
        };
        let material = Style {
            name: "Material".to_owned(),
            fallback: Some("Basic".to_owned()),
        };
        let carried = reached(Some(basic), &["QtQuick/Controls/Basic/Button"]);
        assert_eq!(carried.style_line(), "style: Basic");
        assert_eq!(
            carried.files_line(),
            "carries QtQuick/Controls/Basic/Button"
        );
        assert_eq!(
            carried.to_string(),
            "style: Basic\ncarries QtQuick/Controls/Basic/Button"
        );
        let carried = reached(Some(material), &[]);
        assert_eq!(
            carried.style_line(),
            "style: Material, falling back to Basic"
        );
        assert_eq!(carried.files_line(), "carries no style files");
        assert_eq!(reached(None, &[]).style_line(), "style: none");
        assert_eq!(Carried::Every.style_line(), "carries every style");
    }

    #[test]
    fn a_style_imported_by_name_is_the_style_whatever_the_variables_say() {
        let style = chose(vars(&[("QT_QUICK_CONTROLS_STYLE", "Fusion")]), |_| None);
        let universal =
            style_of(&reaching(&["QtQuick.Controls.Universal"]), style.clone()).unwrap();
        assert_eq!(universal.name, "Universal");
        assert_eq!(universal.fallback.as_deref(), Some("Basic"));
        let basic = style_of(&reaching(&["QtQuick.Controls.Basic"]), style.clone()).unwrap();
        assert_eq!(basic.name, "Basic");
        assert_eq!(basic.fallback, None);
        // The chosen style reached with another, imported for its
        // attached properties, stays the chosen one.
        let both = reaching(&["QtQuick.Controls.Fusion", "QtQuick.Controls.Material"]);
        assert_eq!(style_of(&both, style.clone()).unwrap().name, "Fusion");
        // Two styles imported by name, neither the chosen one: no import
        // order says which one draws, so the chosen one is recorded.
        let two = reaching(&["QtQuick.Controls.Universal", "QtQuick.Controls.Material"]);
        let recorded = style_of(&two, style).unwrap();
        assert_eq!(recorded.name, "Fusion");
        assert_eq!(recorded.fallback.as_deref(), Some("Basic"));
    }

    #[test]
    fn the_styles_recorded_take_in_each_style_a_carried_file_is_under() {
        let files: BTreeSet<String> = [
            "QtQuick/Controls/Universal/Button",
            "QtQuick/Controls/Universal/impl/Panel",
            "QtQuick/Controls/impl/Helper",
            "QtQuick/Controls/basic/Label",
            "Ljos/Controls/Button",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(
            with_carried(vec!["Fusion".to_owned(), "Basic".to_owned()], &files),
            ["Fusion", "Basic", "Universal"]
        );
    }

    #[test]
    fn a_style_pack_is_named_for_the_pack_it_is_beside() {
        let dir = Path::new("/out");
        assert_eq!(
            pack_path(&dir.join("qml.pack"), STYLE_PACK),
            dir.join("style.pack")
        );
        assert_eq!(
            pack_path(&dir.join("app.pack"), STYLES_PACK),
            dir.join("app.styles.pack")
        );
    }

    #[test]
    fn the_styles_carried_are_the_style_its_fallback_and_those_kept_once_each() {
        let material = Style {
            name: "Material".to_owned(),
            fallback: Some("Basic".to_owned()),
        };
        let kept = ["Universal".to_owned(), "basic".to_owned()];
        assert_eq!(
            styles_of(Some(&material), &kept),
            ["Material", "Basic", "Universal"]
        );
        assert_eq!(styles_of(None, &kept), ["Universal", "basic"]);
    }

    #[test]
    fn a_filtered_pack_has_only_the_files_named() {
        let full = ljos_controls::style_kit::embedded_pack();
        let files = BTreeSet::from(["QtQuick/Controls/Basic/Button".to_owned()]);
        let pack = filter(full, &files);
        let kept: Vec<&str> = ljos_controls::style_kit::pack_entries(&pack)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(kept, ["QtQuick/Controls/Basic/Button"]);
        assert!(pack.len() < full.len());
        assert!(keys_have(&keys()[..], "QtQuick/Controls/Fusion/Button"));
    }

    fn keys_have(keys: &[String], key: &str) -> bool {
        keys.iter().any(|k| k == key)
    }
}
