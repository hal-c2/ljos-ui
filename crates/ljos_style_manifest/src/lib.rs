//! A Qt Quick Controls style as doc.qt.io describes it: which controls it
//! draws, its attached type, enums, environment variables and
//! `qtquickcontrols2.conf` keys.
//!
//! The manifests in `crates/ljos_styles/manifests/` are written by
//! `ljos_style_sync` from the documentation and committed (they come from
//! documentation, not from a Qt installation, so ARCHITECTURE.md D1 allows
//! them). `ljos_styles`' build script turns them into property tables and
//! its tests hold the style files to them, so what a new Qt release adds
//! shows up as a failing check instead of a silent gap
//! (docs/research/native-styles.md, "The manifest").
//!
//! The field names are the TOML keys, exactly as the plan shows them. A few
//! fields the plan does not show (`since`, `description`) are optional;
//! they and a control's empty `fallback` and `notes` are left out of the
//! TOML, so 60 supported controls read as 60 short entries.

use std::{collections::BTreeSet, fmt, path::Path};

use serde::{Deserialize, Serialize};

/// The styles Qt ships, by the names an import and `QT_QUICK_CONTROLS_STYLE`
/// use. A control's `fallback` and a manifest's `fallback_style` name one.
pub const KNOWN_STYLES: &[&str] = &[
    "Basic",
    "Fusion",
    "Imagine",
    "Material",
    "Universal",
    "macOS",
    "iOS",
    "Windows",
    "FluentWinUI3",
];

/// Where a style can run or is the default, as the docs name platforms.
/// `all` is only for `platforms`.
pub const KNOWN_PLATFORMS: &[&str] = &["all", "android", "ios", "linux", "macos", "windows"];

/// One style's manifest: one `<style>.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Manifest {
    /// Qt's name for the style, as imported (`Material`, `macOS`).
    pub style: String,
    /// The compat module, `QtQuick.Controls.<Style>`.
    pub module: String,
    /// The module with `Ljos.Controls`' API drawn in this style.
    pub dialect_module: String,
    /// The docs' version the manifest was read from, `major.minor`.
    pub qt_version: String,
    /// The pages it was read from.
    pub sources: Vec<String>,
    /// Where Qt ships it: `all`, or the platforms it is limited to.
    pub platforms: Vec<String>,
    /// Where Qt makes it the default style.
    pub default_on: Vec<String>,
    /// What Qt says draws a control the style has none of.
    pub fallback_style: String,
    /// The Qt version the docs say the style appeared in; empty when unstated.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub since: String,
    pub controls: Vec<Control>,
    pub attached: Vec<Attached>,
    pub enums: Vec<Enum>,
    pub environment: Vec<EnvVar>,
    pub conf: Vec<ConfKey>,
}

/// A control of Basic's set, or one the style's page names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Control {
    pub name: String,
    /// False when the docs say the style has none of it.
    pub supported: bool,
    /// The style to borrow it from when unsupported. Kept across a re-sync.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fallback: String,
    /// What the docs say of it in this style. Kept across a re-sync.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

/// An attached type the style documents (`Material.*`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Attached {
    pub name: String,
    pub properties: Vec<Property>,
    pub methods: Vec<Method>,
}

/// One attached property.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Property {
    pub name: String,
    /// The QML type as the docs write it (`color`, `enumeration`, `int`).
    pub r#type: String,
    /// The default as the docs state it; empty when unstated.
    pub default: String,
    /// The docs say the value propagates to children.
    pub inherits: bool,
    pub readonly: bool,
    /// The Qt version the docs say it was added in; empty when unstated.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub since: String,
    /// Whether a stored value is all it is. Kept across a re-sync.
    pub behaviour: Behaviour,
}

/// Whether a property is plain data the generated table can hold, or needs
/// code written for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Behaviour {
    /// A stored value: the generated property table is all it needs.
    #[default]
    Data,
    /// Needs code; a test names it until code covers it.
    Hand,
}

impl Behaviour {
    pub fn as_str(self) -> &'static str {
        match self {
            Behaviour::Data => "data",
            Behaviour::Hand => "hand",
        }
    }
}

impl fmt::Display for Behaviour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// So code written against the plan's TOML (`behaviour == "hand"`) reads as
// it does there.
impl PartialEq<&str> for Behaviour {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<str> for Behaviour {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

/// One attached method.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Method {
    pub name: String,
    /// As the docs write it: `color color(enumeration predefined, enumeration shade)`.
    pub signature: String,
}

/// An enumeration the docs list the values of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Enum {
    /// The type its values are written on (`Material` in `Material.Pink`).
    pub owner: String,
    pub name: String,
    /// In the docs' order.
    pub values: Vec<String>,
}

/// An environment variable the style reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvVar {
    pub name: String,
    /// The values the docs allow, as they state them.
    pub values: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A `qtquickcontrols2.conf` key the style reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfKey {
    /// The section: `Controls`, or the style's own (`Material`).
    pub group: String,
    /// The key, with its sub-group as the file writes it (`Font\Family`).
    pub key: String,
    pub values: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("not a style manifest: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("cannot write the manifest: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("{0}")]
    Invalid(#[from] Invalid),
}

/// Everything `validate` found wrong, one line each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invalid {
    pub style: String,
    pub problems: Vec<String>,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = if self.style.is_empty() {
            "manifest"
        } else {
            &self.style
        };
        write!(f, "{style} manifest: {}", self.problems.join("; "))
    }
}

// By hand rather than derived: the message picks a word when the style is
// unnamed, which an `#[error]` format cannot.
impl std::error::Error for Invalid {}

/// Reads a manifest. It is not validated, so a tool can load one a hand
/// edit broke and say what is wrong; call [`Manifest::validate`].
pub fn parse(text: &str) -> Result<Manifest, Error> {
    Ok(toml::from_str(text)?)
}

/// Reads and validates the manifest at `path`.
pub fn read(path: &Path) -> Result<Manifest, Error> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.display().to_string(),
        source,
    })?;
    let manifest = parse(&text)?;
    manifest.validate()?;
    Ok(manifest)
}

/// The TOML a manifest is committed as.
pub fn to_toml_string(manifest: &Manifest) -> Result<String, Error> {
    Ok(toml::to_string_pretty(manifest)?)
}

impl Manifest {
    pub fn to_toml_string(&self) -> Result<String, Error> {
        to_toml_string(self)
    }

    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.name == name)
    }

    pub fn attached(&self, name: &str) -> Option<&Attached> {
        self.attached.iter().find(|a| a.name == name)
    }

    pub fn enumeration(&self, owner: &str, name: &str) -> Option<&Enum> {
        self.enums
            .iter()
            .find(|e| e.owner == owner && e.name == name)
    }

    /// Checks what serde cannot: names are unique, every fallback names a
    /// style, and the platforms are ones the docs name.
    pub fn validate(&self) -> Result<(), Invalid> {
        let mut problems = Vec::new();
        let mut problem = |p: String| problems.push(p);

        if self.style.is_empty() {
            problem("`style` is empty".into());
        }
        if self.module.is_empty() {
            problem("`module` is empty".into());
        }
        if !is_version(&self.qt_version) {
            problem(format!(
                "`qt_version` {:?} is not major.minor",
                self.qt_version
            ));
        }
        if !self.fallback_style.is_empty() && !is_style(&self.fallback_style) {
            problem(format!(
                "`fallback_style` {:?} names no style",
                self.fallback_style
            ));
        }
        for p in &self.platforms {
            if !KNOWN_PLATFORMS.contains(&p.as_str()) {
                problem(format!("platform {p:?} is not one of {KNOWN_PLATFORMS:?}"));
            }
        }
        for p in &self.default_on {
            if p == "all" || !KNOWN_PLATFORMS.contains(&p.as_str()) {
                problem(format!("`default_on` {p:?} is not a platform"));
            }
        }

        for name in duplicates(self.controls.iter().map(|c| c.name.clone())) {
            problem(format!("control {name} is listed twice"));
        }
        for c in &self.controls {
            if c.name.is_empty() {
                problem("a control has no name".into());
            }
            if !c.fallback.is_empty() {
                if !is_style(&c.fallback) {
                    problem(format!(
                        "{}: fallback {:?} names no style",
                        c.name, c.fallback
                    ));
                } else if c.fallback == self.style {
                    problem(format!("{}: falls back to its own style", c.name));
                }
            }
            if !c.supported && c.fallback.is_empty() {
                problem(format!("{} is unsupported and names no fallback", c.name));
            }
        }

        for name in duplicates(self.attached.iter().map(|a| a.name.clone())) {
            problem(format!("attached type {name} is listed twice"));
        }
        for a in &self.attached {
            for name in duplicates(a.properties.iter().map(|p| p.name.clone())) {
                problem(format!("{}.{name} is listed twice", a.name));
            }
            for p in &a.properties {
                if p.name.is_empty() || p.r#type.is_empty() {
                    problem(format!("{}: a property has no name or type", a.name));
                }
                if !p.since.is_empty() && !is_version(&p.since) {
                    problem(format!(
                        "{}.{}: `since` {:?} is not major.minor",
                        a.name, p.name, p.since
                    ));
                }
            }
            for sig in duplicates(
                a.methods
                    .iter()
                    .map(|m| format!("{} {}", m.name, m.signature)),
            ) {
                problem(format!("{}: method {sig} is listed twice", a.name));
            }
        }

        for name in duplicates(self.enums.iter().map(|e| format!("{}.{}", e.owner, e.name))) {
            problem(format!("enum {name} is listed twice"));
        }
        for e in &self.enums {
            for v in duplicates(e.values.iter().cloned()) {
                problem(format!("enum {}.{} lists {v} twice", e.owner, e.name));
            }
        }
        for name in duplicates(self.environment.iter().map(|e| e.name.clone())) {
            problem(format!("environment variable {name} is listed twice"));
        }
        for key in duplicates(self.conf.iter().map(|c| format!("[{}] {}", c.group, c.key))) {
            problem(format!("conf key {key} is listed twice"));
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(Invalid {
                style: self.style.clone(),
                problems,
            })
        }
    }
}

fn is_style(name: &str) -> bool {
    KNOWN_STYLES.contains(&name)
}

fn is_version(v: &str) -> bool {
    let mut parts = v.split('.');
    let ok =
        |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// The names that occur more than once, each once, in first-seen order.
fn duplicates(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut twice = Vec::new();
    for name in names {
        if !seen.insert(name.clone()) && !twice.contains(&name) {
            twice.push(name);
        }
    }
    twice
}

#[cfg(test)]
mod tests {
    use super::*;

    // The plan's example, as docs/research/native-styles.md shows it.
    const PLAN: &str = r#"
style = "Material"
module = "QtQuick.Controls.Material"
dialect_module = "Ljos.Controls.Material"
qt_version = "6.11"
sources = ["https://doc.qt.io/qt-6/qtquickcontrols-material.html"]
platforms = ["all"]
default_on = ["android"]
fallback_style = "Basic"

[[controls]]
name = "Button"
supported = true
fallback = ""
notes = ""

[[attached]]
name = "Material"
[[attached.properties]]
name = "accent"
type = "color"
default = "Material.Pink"
inherits = true
readonly = false
since = "6.0"
behaviour = "data"
[[attached.methods]]
name = "color"
signature = "color color(enumeration predefined, enumeration shade)"

[[enums]]
owner = "Material"
name = "Color"
values = ["Red", "Pink", "Purple"]

[[environment]]
name = "QT_QUICK_CONTROLS_MATERIAL_THEME"
values = "Light, Dark, System"
[[conf]]
group = "Material"
key = "Theme"
values = "Light, Dark, System"
"#;

    #[test]
    fn reads_the_plans_example() {
        let m = parse(PLAN).unwrap();
        m.validate().unwrap();
        assert_eq!(m.style, "Material");
        assert_eq!(m.controls[0].name, "Button");
        let accent = &m.attached("Material").unwrap().properties[0];
        assert_eq!(accent.r#type, "color");
        assert!(accent.inherits);
        assert!(accent.behaviour == "data");
        assert_eq!(m.enumeration("Material", "Color").unwrap().values.len(), 3);
        assert_eq!(m.conf[0].group, "Material");
    }

    #[test]
    fn round_trips() {
        let m = parse(PLAN).unwrap();
        let again = parse(&to_toml_string(&m).unwrap()).unwrap();
        assert_eq!(m, again);
    }

    #[test]
    fn omitted_fields_take_their_defaults() {
        let m = parse("style = \"iOS\"\nmodule = \"QtQuick.Controls.iOS\"\nqt_version = \"6.12\"\n[[controls]]\nname = \"Button\"\nsupported = true\n").unwrap();
        m.validate().unwrap();
        assert_eq!(m.controls[0].notes, "");
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        // A misspelt hand field would otherwise vanish on the next sync.
        assert!(
            parse("style = \"iOS\"\n[[controls]]\nname = \"Button\"\nfallbak = \"Basic\"\n")
                .is_err()
        );
    }

    #[test]
    fn behaviour_is_data_or_hand() {
        let text = PLAN.replace("behaviour = \"data\"", "behaviour = \"code\"");
        assert!(parse(&text).is_err());
    }

    #[test]
    fn says_every_problem() {
        let mut m = parse(PLAN).unwrap();
        m.controls.push(m.controls[0].clone());
        m.controls.push(Control {
            name: "Tumbler".into(),
            supported: false,
            fallback: "Cupertino".into(),
            notes: String::new(),
        });
        m.controls.push(Control {
            name: "Dial".into(),
            supported: false,
            ..Control::default()
        });
        m.qt_version = "6".into();
        let err = m.validate().unwrap_err();
        let text = err.to_string();
        assert!(text.contains("Button is listed twice"), "{text}");
        assert!(text.contains("\"Cupertino\" names no style"), "{text}");
        assert!(
            text.contains("Dial is unsupported and names no fallback"),
            "{text}"
        );
        assert!(text.contains("not major.minor"), "{text}");
    }
}
