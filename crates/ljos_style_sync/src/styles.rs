//! The styles this tool keeps manifests of, and the pages it reads.

/// One style: what is fixed by Ljós (its file and dialect module) and where
/// Qt documents it. Everything else in a manifest comes from the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// The manifest's file stem and the `--style` name.
    pub id: &'static str,
    /// Qt's name, as imported.
    pub name: &'static str,
    /// Ljós's module with `Ljos.Controls`' API in this style
    /// (docs/research/native-styles.md, Goal).
    pub dialect_module: &'static str,
    /// The page's name under `https://doc.qt.io/qt-<version>/`.
    pub page: &'static str,
}

pub const STYLES: &[Style] = &[
    Style {
        id: "ios",
        name: "iOS",
        dialect_module: "Ljos.Controls.iOS",
        page: "qtquickcontrols-ios.html",
    },
    Style {
        id: "macos",
        name: "macOS",
        dialect_module: "Ljos.Controls.macOS",
        page: "qtquickcontrols-macos.html",
    },
    Style {
        id: "material",
        name: "Material",
        dialect_module: "Ljos.Controls.Material",
        page: "qtquickcontrols-material.html",
    },
    Style {
        id: "windows",
        name: "Windows",
        dialect_module: "Ljos.Controls.Windows",
        page: "qtquickcontrols-windows.html",
    },
    Style {
        id: "fluentwinui3",
        name: "FluentWinUI3",
        dialect_module: "Ljos.Controls.Fluent",
        page: "qtquickcontrols-fluentwinui3.html",
    },
];

/// Pages every manifest reads besides its style's own: the list of styles
/// and the platform defaults, the conf file's keys, and the environment
/// variables.
pub const STYLES_PAGE: &str = "qtquickcontrols-styles.html";
pub const CONF_PAGE: &str = "qtquickcontrols-configuration.html";
pub const ENV_PAGE: &str = "qtquickcontrols-environment.html";

pub fn find(id: &str) -> Option<&'static Style> {
    STYLES
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(id) || s.name.eq_ignore_ascii_case(id))
}

/// The base the pages are read from: `qt-6` (the newest) unless a version
/// is asked for.
pub fn base_url(version: Option<&str>) -> String {
    match version {
        Some(v) => format!("https://doc.qt.io/qt-{v}/"),
        None => "https://doc.qt.io/qt-6/".to_owned(),
    }
}
