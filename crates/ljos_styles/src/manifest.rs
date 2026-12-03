//! What the docs say of each enabled style, as tables: `build.rs` writes
//! `STYLES` from `manifests/*.toml` in these types. Kept to plain
//! `'static` data so the crate needs no parser of TOML at run time.

/// One enabled style.
#[derive(Debug)]
pub struct Style {
    /// Qt's name for it, as imported (`Material`, `FluentWinUI3`).
    pub style: &'static str,
    /// `QtQuick.Controls.<style>`.
    pub module: &'static str,
    /// The module with `Ljos.Controls`' API in this style.
    pub dialect_module: &'static str,
    /// The compat files' directory in the pack (`QtQuick/Controls/Material`).
    pub directory: &'static str,
    /// The dialect files' directory in the pack (`Ljos/Controls/Fluent`).
    pub dialect_directory: &'static str,
    /// The dialect module's singleton of the style's roles and sizes.
    pub theme: &'static str,
    /// The docs' version the manifest was read from; empty with no manifest.
    pub qt_version: &'static str,
    pub platforms: &'static [&'static str],
    /// Where Qt makes it the default style.
    pub default_on: &'static [&'static str],
    /// What draws a control the style has none of, by Qt's name.
    pub fallback_style: &'static str,
    pub controls: &'static [Control],
    pub attached: &'static [Attached],
    pub enums: &'static [Enum],
    pub environment: &'static [Environment],
    pub conf: &'static [Conf],
}

/// A control of Basic's set, or one the style's page names.
#[derive(Debug)]
pub struct Control {
    pub name: &'static str,
    /// False when the docs say the style has none of it.
    pub supported: bool,
    /// The style it is borrowed from when there is no file of it here.
    pub fallback: &'static str,
}

/// An attached type the style documents (`Material.*`).
#[derive(Debug)]
pub struct Attached {
    pub name: &'static str,
    pub properties: &'static [Property],
    pub methods: &'static [Method],
}

/// One attached property.
#[derive(Debug)]
pub struct Property {
    pub name: &'static str,
    /// The QML type as the docs write it (`color`, `enumeration`).
    pub ty: &'static str,
    /// The default as the docs state it.
    pub default_text: &'static str,
    /// That default as a value, for a property that is plain data.
    pub default: DataDefault,
    /// The value propagates to children.
    pub inherits: bool,
    pub readonly: bool,
    pub since: &'static str,
    /// Needs code written for it (`behaviour = "hand"`).
    pub hand: bool,
}

/// A data property's default, read from the docs' text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DataDefault {
    /// Unstated, or the property is not plain data.
    None,
    /// ARGB.
    Color(u32),
    Bool(bool),
    Number(f64),
    /// A value of one of the style's enumerations (`Material.Pink`), with
    /// its index in the docs' order.
    Enum {
        owner: &'static str,
        name: &'static str,
        value: &'static str,
        index: u32,
    },
    /// What the docs state, as they state it, when it reads as none of
    /// the above.
    Text(&'static str),
}

/// One attached method.
#[derive(Debug)]
pub struct Method {
    pub name: &'static str,
    pub signature: &'static str,
}

/// An enumeration whose values the docs list.
#[derive(Debug)]
pub struct Enum {
    /// The type its values are written on (`Material` in `Material.Pink`).
    pub owner: &'static str,
    pub name: &'static str,
    /// In the docs' order.
    pub values: &'static [&'static str],
}

/// An environment variable the style reads.
#[derive(Debug)]
pub struct Environment {
    pub name: &'static str,
    pub values: &'static str,
}

/// A `qtquickcontrols2.conf` key the style reads.
#[derive(Debug)]
pub struct Conf {
    pub group: &'static str,
    pub key: &'static str,
    pub values: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/manifest.rs"));

impl Style {
    pub fn control(&self, name: &str) -> Option<&'static Control> {
        self.controls.iter().find(|c| c.name == name)
    }

    pub fn attached(&self, name: &str) -> Option<&'static Attached> {
        self.attached.iter().find(|a| a.name == name)
    }
}

/// The enabled style Qt calls `style`.
pub fn style(style: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.style == style)
}
