//! The controls of a shaken build (docs/research/14-tree-shaking.md §7,
//! step S4): the style a program is drawn in is chosen when its QML is
//! compiled, so its build carries that style's files, and only those its
//! QML reaches, in packs of its own beside its QML's. A program that is
//! not shaken registers the whole of [`crate::registration::CONTROLS`].

use ljos_engine::{Engine, LogLevel};

use crate::util::CATEGORY;

/// What a shaken build carries of the styles: the style it was built for
/// and the packs of the style files its QML reaches, which `ljos::build`
/// writes beside its QML's pack.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// The style the program's QML was compiled for, as Qt names it
    /// (`Basic`, `Material`); empty when its QML names none of
    /// `QtQuick.Controls`' modules (a program in Ljós's dialect).
    pub style: &'static str,
    /// Every style the build carries files of, `style` and its fallback
    /// first, then those it was told to keep (`--keep-style`).
    pub styles: &'static [&'static str],
    /// The files of this crate's pack the program reaches.
    pub pack: &'static [u8],
    /// The files of `ljos_styles`' pack the program reaches: Material's
    /// and macOS's of that crate are drawn over this crate's.
    pub styles_pack: &'static [u8],
}

#[derive(Default)]
struct BuiltSlot(std::cell::Cell<Option<Built>>);

/// Registers the controls as the shaken build `built` has them: the
/// native types, and of the styles only the files of its packs. A
/// program's `modules.rs` calls it in place of registering
/// [`crate::registration::CONTROLS`]. It then says, as an error, when the
/// program was started with a style its build left out.
pub fn register_built(engine: &Engine, built: Built) {
    engine.extension::<BuiltSlot>().0.set(Some(built));
    engine.register_part(&crate::registration::BUILT);
}

/// What [`register_built`] was given: `ljos_styles`' part reads its pack
/// from it.
pub fn built(engine: &Engine) -> Option<Built> {
    engine.extension::<BuiltSlot>().0.get()
}

pub(crate) fn register_built_part(engine: &Engine) {
    let Some(built) = built(engine) else {
        // Registered without `register_built`: nothing says what the build
        // carries. Not the whole of the controls: naming the full pack
        // here would link it into every shaken binary, which is what the
        // shaken build is for leaving out.
        crate::util::warn(
            engine,
            "controls::BUILT was registered without register_built: no style files",
        );
        crate::register_built_controls(engine, &[]);
        return;
    };
    crate::register_built_controls(engine, built.pack);
    check_style(
        engine,
        built.style,
        built.styles,
        |name| std::env::var(name).ok(),
        |path| std::fs::read_to_string(path).ok(),
    );
}

/// The files a control's code makes objects of by key in its style, which
/// no QML names: a control's file of the first name keeps the files of
/// the others in its style's directory, Basic's when the style has none.
/// The shared tool tip is made in the style of the item it is attached to
/// (`tooltip.rs`), a text field's and a text area's edit menu in theirs
/// (`context_menu.rs`).
pub const MADE_IN_STYLE: &[(&str, &[&str])] = &[
    ("ToolTip", &["ToolTip"]),
    ("TextField", &["Menu", "MenuItem", "MenuSeparator"]),
    ("TextArea", &["Menu", "MenuItem", "MenuSeparator"]),
];

/// The styles Ljós draws, this crate's and `ljos_styles`', as Qt names
/// them: a name among them a build left out is a build to make again, and
/// any other is a style of the program's own, which a build compiles from
/// its files or does not have.
const KNOWN: &[&str] = &[
    "Basic",
    "Fusion",
    "Material",
    "Universal",
    "macOS",
    "iOS",
    "Windows",
    "FluentWinUI3",
];

/// Logs an error when the program is started with a style its build left
/// out: `QT_QUICK_CONTROLS_STYLE` from `var`, else `Style` in the
/// `[Controls]` group of the file `QT_QUICK_CONTROLS_CONF` names, read with
/// `read`. `style` is the style the build was compiled for and `styles`
/// those it carries. The style is chosen as the program is compiled, so
/// the program still draws in `style`; the error says so, and how a build
/// keeps the other.
pub fn check_style(
    engine: &Engine,
    style: &str,
    styles: &[&str],
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) {
    if style.is_empty() {
        // Its QML names no style: what a variable says draws nothing.
        return;
    }
    let given =
        |value: Option<String>| value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let (named, from) = match given(var("QT_QUICK_CONTROLS_STYLE")) {
        Some(name) => (name, "QT_QUICK_CONTROLS_STYLE"),
        None => {
            let conf = var("QT_QUICK_CONTROLS_CONF");
            let Some(name) = given(
                conf.as_deref()
                    .and_then(&read)
                    .and_then(|text| controls_value(&text, "Style")),
            ) else {
                return;
            };
            (name, "the Style of QT_QUICK_CONTROLS_CONF")
        }
    };
    let Some(known) = KNOWN.iter().find(|k| k.eq_ignore_ascii_case(&named)) else {
        return;
    };
    if known.eq_ignore_ascii_case(style) || styles.iter().any(|s| s.eq_ignore_ascii_case(known)) {
        return;
    }
    engine.log(
        LogLevel::Critical,
        CATEGORY,
        format!(
            "{from} names {known}, which this build left out: the program was built for \
             {style} and draws in it. Build it with QT_QUICK_CONTROLS_STYLE={known} to draw in \
             {known}, or keep {known}'s files with --keep-style {known} \
             (--keep 'QtQuick/Controls/{known}/*')"
        ),
    );
}

/// `key` in the `[Controls]` group of an INI text, as Qt reads the
/// configuration file: the key in any case, the value without quotes.
fn controls_value(text: &str, key: &str) -> Option<String> {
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

    fn errors(style: &str, styles: &[&str], vars: &[(&str, &str)], conf: &str) -> Vec<String> {
        let engine = Engine::new();
        let var = |name: &str| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        };
        check_style(&engine, style, styles, var, |_| Some(conf.to_owned()));
        engine.take_log().iter().map(|e| e.line()).collect()
    }

    #[test]
    fn a_style_the_build_left_out_is_an_error_that_names_the_keep_flags() {
        let lines = errors(
            "Basic",
            &["Basic"],
            &[("QT_QUICK_CONTROLS_STYLE", "Universal")],
            "",
        );
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("error: "), "{lines:?}");
        assert!(
            lines[0].contains("QT_QUICK_CONTROLS_STYLE names Universal, which this build left out"),
            "{lines:?}"
        );
        assert!(lines[0].contains("--keep-style Universal"), "{lines:?}");
        assert!(
            lines[0].contains("--keep 'QtQuick/Controls/Universal/*'"),
            "{lines:?}"
        );
    }

    #[test]
    fn the_style_built_for_or_kept_says_nothing() {
        let style = |name: &'static str| [("QT_QUICK_CONTROLS_STYLE", name)];
        assert!(errors("Basic", &["Basic"], &style("Basic"), "").is_empty());
        // Qt's names in another case are the same style.
        assert!(errors("Basic", &["Basic"], &style("basic"), "").is_empty());
        // A fallback or a kept style is carried.
        assert!(errors("Material", &["Material", "Basic"], &style("Basic"), "").is_empty());
        assert!(errors("Basic", &["Basic", "Fusion"], &style("Fusion"), "").is_empty());
        // A style of the program's own is not Ljós's to know of.
        assert!(errors("Basic", &["Basic"], &style("Kit"), "").is_empty());
        // Nothing named, or a program that names no style.
        assert!(errors("Basic", &["Basic"], &[], "").is_empty());
        assert!(errors("", &[], &style("Universal"), "").is_empty());
    }

    #[test]
    fn the_configuration_file_is_read_after_the_variable() {
        let conf = "[Controls]\nstyle=\"Material\"\n";
        let file = ("QT_QUICK_CONTROLS_CONF", "x.conf");
        let lines = errors("Basic", &["Basic"], &[file], conf);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("the Style of QT_QUICK_CONTROLS_CONF names Material"),
            "{lines:?}"
        );
        // The variable comes first.
        let both = [file, ("QT_QUICK_CONTROLS_STYLE", "Basic")];
        assert!(errors("Basic", &["Basic"], &both, conf).is_empty());
        // Another group's `Style` is not the controls'.
        assert!(errors("Basic", &["Basic"], &[file], "[Other]\nStyle=Material\n").is_empty());
    }
}
