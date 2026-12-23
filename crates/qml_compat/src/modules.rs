//! The Qt modules a file may import, one row each, and what the pass makes
//! of each: the Ljós module it lowers to, what becomes of its import line,
//! and where a name it has is looked up. What the pass does with an import
//! of Qt's is read from here, not written once per module where it is used.

use std::cell::Cell;

use qt_types::Module;

use crate::{
    CONTROLS, CORE, Cause, LAYOUT, MATERIAL, MEDIA, MODELS, MODELS_MODULE, MODULE, NET, PDF,
    QT_DIALOGS, QT_MATERIAL, QT_UNIVERSAL, SCENE3D, SCENE3D_EFFECTS, SCENE3D_HELPERS,
    SCENE3D_PARTICLES, SCENE3D_PHYSICS, SENSORS, UNIVERSAL, rules,
};
use crate::{LOCAL_STORAGE, LOTTIE, PARTICLES, PLATFORM, PLATFORM_MENUS, POSITIONING, TIMELINE};

/// A module of Ljós's that a lowered file imports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ljos {
    Ui,
    Core,
    Models,
    Layout,
    Controls,
    Media,
    Net,
    Timeline,
    LocalStorage,
    Lottie,
    Positioning,
    Particles,
    Platform,
    PlatformMenus,
    Sensors,
    Pdf,
    Material,
    Scene3D,
    Scene3DHelpers,
    Scene3DParticles,
    Scene3DPhysics,
    Scene3DEffects,
    Universal,
    Fusion,
    MacOs,
    Ios,
    Windows,
    Fluent,
}

impl Ljos {
    /// In the order a shared line names them: `import Ljos.Ui; import
    /// Ljos.Core; import Ljos.Models; import Ljos.Layout`.
    pub(crate) const ALL: [Ljos; 28] = [
        Ljos::Ui,
        Ljos::Core,
        Ljos::Models,
        Ljos::Layout,
        Ljos::Controls,
        Ljos::Media,
        Ljos::Net,
        Ljos::Timeline,
        Ljos::LocalStorage,
        Ljos::Lottie,
        Ljos::Positioning,
        Ljos::Particles,
        Ljos::Platform,
        Ljos::PlatformMenus,
        Ljos::Sensors,
        Ljos::Pdf,
        Ljos::Material,
        Ljos::Scene3D,
        Ljos::Scene3DHelpers,
        Ljos::Scene3DParticles,
        Ljos::Scene3DPhysics,
        Ljos::Scene3DEffects,
        Ljos::Universal,
        Ljos::Fusion,
        Ljos::MacOs,
        Ljos::Ios,
        Ljos::Windows,
        Ljos::Fluent,
    ];

    pub(crate) fn uri(self) -> &'static str {
        match self {
            Ljos::Ui => MODULE,
            Ljos::Core => CORE,
            Ljos::Models => MODELS_MODULE,
            Ljos::Layout => LAYOUT,
            Ljos::Controls => CONTROLS,
            Ljos::Media => MEDIA,
            Ljos::Net => NET,
            Ljos::Timeline => TIMELINE,
            Ljos::LocalStorage => LOCAL_STORAGE,
            Ljos::Lottie => LOTTIE,
            Ljos::Positioning => POSITIONING,
            Ljos::Particles => PARTICLES,
            Ljos::Platform => PLATFORM,
            Ljos::PlatformMenus => PLATFORM_MENUS,
            Ljos::Sensors => SENSORS,
            Ljos::Pdf => PDF,
            Ljos::Material => MATERIAL,
            Ljos::Scene3D => SCENE3D,
            Ljos::Scene3DHelpers => SCENE3D_HELPERS,
            Ljos::Scene3DParticles => SCENE3D_PARTICLES,
            Ljos::Scene3DPhysics => SCENE3D_PHYSICS,
            Ljos::Scene3DEffects => SCENE3D_EFFECTS,
            Ljos::Universal => UNIVERSAL,
            Ljos::Fusion => "Ljos.Controls.Fusion",
            Ljos::MacOs => "Ljos.Controls.macOS",
            Ljos::Ios => "Ljos.Controls.iOS",
            Ljos::Windows => "Ljos.Controls.Windows",
            Ljos::Fluent => "Ljos.Controls.Fluent",
        }
    }

    /// The module whose line this one's is, when no Qt import of the file
    /// lowers to it: a file of `QtQuick` alone has `Ljos.Core` on
    /// `Ljos.Ui`'s line, and one of `QtQml` alone `Ljos.Ui` on
    /// `Ljos.Core`'s. Ljós's controls, and the modules of what Qt has in
    /// add-ons (media, network, sensors, PDF documents, timelines, 3D scenes,
    /// …), are only ever on a line of their own.
    fn shares(self) -> Option<Ljos> {
        match self {
            Ljos::Ui => Some(Ljos::Core),
            Ljos::Core | Ljos::Models | Ljos::Layout => Some(Ljos::Ui),
            Ljos::Controls
            | Ljos::Media
            | Ljos::Net
            | Ljos::Timeline
            | Ljos::LocalStorage
            | Ljos::Lottie
            | Ljos::Positioning
            | Ljos::Particles
            | Ljos::Platform
            | Ljos::PlatformMenus
            | Ljos::Sensors
            | Ljos::Pdf
            | Ljos::Material
            | Ljos::Scene3D
            | Ljos::Scene3DHelpers
            | Ljos::Scene3DParticles
            | Ljos::Scene3DPhysics
            | Ljos::Scene3DEffects
            | Ljos::Universal
            | Ljos::Fusion
            | Ljos::MacOs
            | Ljos::Ios
            | Ljos::Windows
            | Ljos::Fluent => None,
        }
    }

    /// Whether the first import that lowers to it takes its line, rather
    /// than the last: a second import of Qt's controls is the first again.
    fn first_takes_the_line(self) -> bool {
        matches!(
            self,
            Ljos::Controls
                | Ljos::Material
                | Ljos::Universal
                | Ljos::Fusion
                | Ljos::MacOs
                | Ljos::Ios
                | Ljos::Windows
                | Ljos::Fluent
        )
    }
}

/// A Qt module, by what the pass does with an import of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Qt {
    /// `QtQuick`, which has `QtQml`'s types too.
    Quick,
    Qml,
    Models,
    Layouts,
    Shapes,
    Effects,
    Window,
    Controls,
    Dialogs,
    Multimedia,
    Network,
    WebSockets,
    Timeline,
    LocalStorage,
    Lottie,
    Positioning,
    Particles,
    /// `QtCore`: its settings, paths and permissions.
    Core,
    /// `Qt.labs.platform`: the menus of the system's own menu bar.
    LabsPlatform,
    Sensors,
    Pdf,
    QmlModels,
    XmlListModel,
    FolderListModel,
    VectorImage,
    /// `QtQuick.Controls.Material`, the Material style by name, whatever
    /// style the program starts with.
    Material,
    Quick3D,
    Quick3DHelpers,
    Particles3D,
    Physics3D,
    Effects3D,
    /// `QtQuick3D.AssetUtils`, whose `RuntimeLoader` `Ljos.Scene3D` has.
    AssetUtils3D,
    /// `QtQuick.Controls.Universal`, the Universal style by name.
    Universal,
    /// `QtQuick.Controls.Fusion`, `.macOS`, `.iOS`, `.Windows` and
    /// `.FluentWinUI3`: styles by name with no attached theme of their own.
    Fusion,
    MacOs,
    Ios,
    Windows,
    FluentWinUI3,
    Synchronizer,
}

impl Qt {
    // Read off the last variant: two branches that each add one module
    // and bump a written number merge to a count one short.
    const COUNT: usize = Qt::Synchronizer as usize + 1;

    /// The Ljós module its types lower to.
    pub(crate) fn lowers_to(self) -> Ljos {
        ROWS.iter()
            .find(|row| row.qt == self)
            .map_or(Ljos::Ui, |row| row.lowers_to)
    }

    /// The module's URI, as its first row says it.
    pub(crate) fn uri(self) -> &'static str {
        ROWS.iter()
            .find(|row| row.qt == self)
            .map_or("QtQuick", |row| row.uri)
    }

    /// The imports that bring its types: `QtQuick` has `QtQml`'s.
    pub(crate) fn brought_by(self) -> &'static [Qt] {
        match self {
            Qt::Qml => &[Qt::Quick, Qt::Qml],
            Qt::Quick => &[Qt::Quick],
            Qt::Models => &[Qt::Models],
            Qt::Layouts => &[Qt::Layouts],
            Qt::Shapes => &[Qt::Shapes],
            Qt::Effects => &[Qt::Effects],
            Qt::Window => &[Qt::Window],
            Qt::Controls => &[Qt::Controls],
            Qt::Dialogs => &[Qt::Dialogs],
            Qt::Multimedia => &[Qt::Multimedia],
            Qt::Network => &[Qt::Network],
            Qt::WebSockets => &[Qt::WebSockets],
            Qt::Timeline => &[Qt::Timeline],
            Qt::LocalStorage => &[Qt::LocalStorage],
            Qt::Lottie => &[Qt::Lottie],
            Qt::Positioning => &[Qt::Positioning],
            Qt::Particles => &[Qt::Particles],
            Qt::Core => &[Qt::Core],
            Qt::LabsPlatform => &[Qt::LabsPlatform],
            Qt::Sensors => &[Qt::Sensors],
            Qt::Pdf => &[Qt::Pdf],
            Qt::QmlModels => &[Qt::QmlModels],
            Qt::XmlListModel => &[Qt::XmlListModel],
            Qt::FolderListModel => &[Qt::FolderListModel],
            Qt::VectorImage => &[Qt::VectorImage],
            Qt::Material => &[Qt::Material],
            Qt::Quick3D => &[Qt::Quick3D],
            Qt::Quick3DHelpers => &[Qt::Quick3DHelpers],
            Qt::Particles3D => &[Qt::Particles3D],
            Qt::Physics3D => &[Qt::Physics3D],
            Qt::Effects3D => &[Qt::Effects3D],
            Qt::AssetUtils3D => &[Qt::AssetUtils3D],
            Qt::Universal => &[Qt::Universal],
            Qt::Fusion => &[Qt::Fusion],
            Qt::MacOs => &[Qt::MacOs],
            Qt::Ios => &[Qt::Ios],
            Qt::Windows => &[Qt::Windows],
            Qt::FluentWinUI3 => &[Qt::FluentWinUI3],
            Qt::Synchronizer => &[Qt::Synchronizer],
        }
    }
}

/// What becomes of an import of a Qt module the file imports under a name
/// (`import QtQuick as Q`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnderName {
    /// The pass takes the name away and lowers the import as without it
    /// (`crate::unalias`): its types are named through the name, which the
    /// lowered file would have to say of several modules of Ljós's.
    Drops,
    /// It is any module's import, which the pass does not lower.
    IsAnother,
}

/// What the pass reads of a Qt module's description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Described {
    /// Read before the imports are, and the file is kept without it: every
    /// name of a file is looked up there.
    Always,
    /// Read where the file imports it; without it, its types are not known.
    WhereImported,
    /// Read where the file imports it, with Ljós's description of the
    /// module it lowers to; without either the file is kept.
    WithLjos,
    /// Not read: its types are another module's.
    No,
}

/// One Qt module, and what the pass makes of it.
#[derive(Debug)]
pub(crate) struct Row {
    pub uri: &'static str,
    pub qt: Qt,
    pub under_name: UnderName,
    /// Whether it is lowered only where the program starts with the style
    /// [`CONTROLS`] draws (`QtQuick.Controls`, whose style is chosen when
    /// the program runs).
    pub styled: bool,
    pub described: Described,
    /// The Ljós module its types are, and its import becomes.
    pub lowers_to: Ljos,
    /// Whether its import may take the line of the module it lowers to.
    /// One that does not is emptied: `Ljos.Ui` has the shapes and what
    /// `QtQuick.Window` names, on `QtQuick`'s line.
    pub takes_the_line: bool,
    /// Whether a name the file reads may be one of its types, and the import
    /// is among those that decide what a name is.
    pub names_types: bool,
}

/// The module of Ljós's that takes the place of the Qt module `uri`, when
/// the pass lowers it: what a `.ljos` file imports in its place
/// (docs/DIALECT.md §4.23, `ljos-qt-import`). None for a module Ljós's API
/// has nothing of yet (`QtLocation`), which a `.ljos` file imports as is.
#[must_use]
pub fn ljos_module_for(uri: &str) -> Option<&'static str> {
    ROWS.iter()
        .find(|row| row.uri == uri)
        .map(|row| row.lowers_to.uri())
}

/// The module of Ljós's that has the Qt module `uri`'s types under their
/// own names, so that a file of Ljós's API which imports it needs that
/// module's import instead and nothing else changed (`QtQuick.Effects`,
/// whose `MultiEffect` is `Ljos.Ui`'s; `QtMultimedia`, whose player is
/// `Ljos.Media`'s; `QtWebSockets`, whose socket is `Ljos.Net`'s;
/// `QtQuick.Pdf`, whose document and viewers are `Ljos.Pdf`'s;
/// `Qt.labs.qmlmodels`, whose chooser and tables are `Ljos.Models`';
/// `QtQuick.Timeline`, `QtQuick.LocalStorage`, `Qt.labs.lottieqt`,
/// `QtPositioning` and `QtQuick.Particles`, whose types are
/// `Ljos.Timeline`'s, `Ljos.LocalStorage`'s, `Ljos.Lottie`'s,
/// `Ljos.Positioning`'s and `Ljos.Particles`'; `QtCore`, whose settings,
/// paths and permissions are `Ljos.Platform`'s; `Qt.labs.platform`,
/// whose menus are `Ljos.Platform.Menus`';
/// `Qt.labs.synchronizer`, whose `Synchronizer` is `Ljos.Core`'s;
/// `QtQuick3D`, whose scene is `Ljos.Scene3D`'s, and
/// `QtQuick3D.AssetUtils`, whose `RuntimeLoader` is too). None
/// for a module whose types the pass renames, or which Ljós's API has
/// nothing of.
#[must_use]
pub fn ljos_module_as_is(uri: &str) -> Option<&'static str> {
    ROWS.iter()
        .find(|row| {
            row.uri == uri
                && matches!(
                    row.qt,
                    Qt::Shapes
                        | Qt::Effects
                        | Qt::VectorImage
                        | Qt::Multimedia
                        | Qt::Network
                        | Qt::WebSockets
                        | Qt::Timeline
                        | Qt::LocalStorage
                        | Qt::Lottie
                        | Qt::Positioning
                        | Qt::Particles
                        | Qt::Core
                        | Qt::LabsPlatform
                        | Qt::Sensors
                        | Qt::Pdf
                        | Qt::QmlModels
                        | Qt::XmlListModel
                        | Qt::FolderListModel
                        | Qt::Synchronizer
                        | Qt::Quick3D
                        | Qt::Quick3DHelpers
                        | Qt::Particles3D
                        | Qt::Physics3D
                        | Qt::Effects3D
                        | Qt::AssetUtils3D
                )
        })
        .map(|row| row.lowers_to.uri())
}

/// Whether `name`, a type a file names bare beside `import uri`, is one
/// of Qt's that [`ljos_module_as_is`] of `uri` does not have: with the
/// import rewritten the name would be named by nothing, so the import stays
/// (`QtMultimedia`'s `MediaRecorder`, which `Ljos.Media` has not built).
/// Where Qt's table describes `uri` the name is `uri`'s; where it does not
/// (a build without the table, or a Qt installed without the add-on, as
/// `QtWebSockets` and `QtSensors` are), Qt's types are not all known, and a
/// name no module of the table has is taken for one. What
/// else might name it (a file beside this one, a component of the file's
/// own, a module the table does not describe) is the caller's to rule out.
#[must_use]
pub fn ljos_module_lacks(uri: &str, name: &str) -> bool {
    let Some(ours) = ljos_module_as_is(uri) else {
        return false;
    };
    if qt_types::module(ours).is_some_and(|module| module.type_named(name).is_some()) {
        return false;
    }
    // Its own types, not those of a module that comes with it (`Item`).
    let own = |types: Option<Vec<&str>>| types.is_some_and(|types| types.contains(&name));
    if own(qt_types::native_types(uri)) || own(qt_types::written_types(uri)) {
        return true;
    }
    qt_types::module(uri).is_none_or(|module| module.is_own)
        && !qt_types::modules().into_iter().any(|uri| {
            qt_types::module(uri).is_some_and(|module| module.type_named(name).is_some())
        })
}

/// The Ljós module the type `name` of `qt`'s lowers to, and whether that
/// module has it, by whatever name. `controls` is the module the file's
/// controls are, and `module` Ljós's description of one.
pub(crate) fn lowered(
    qt: Qt,
    name: &str,
    controls: Ljos,
    module: impl Fn(Ljos) -> Option<&'static Module>,
) -> (Ljos, bool) {
    let has = |ljos: Ljos, name: &str| module(ljos).is_some_and(|m| m.type_named(name).is_some());
    match qt {
        Qt::Layouts => (Ljos::Layout, rules::layout::LOWERED.contains(&name)),
        // The models are [`MODELS_MODULE`]'s.
        Qt::Qml if MODELS.contains(&name) => (Ljos::Models, true),
        Qt::Qml => {
            let new = rules::new_name(name).unwrap_or(name);
            // Qt's QML builtins hold `Easing`, which Ljós keeps beside
            // the animations that read it.
            if name != "Qt" && !has(Ljos::Core, new) && has(Ljos::Ui, new) {
                (Ljos::Ui, true)
            } else {
                (Ljos::Core, name == "Qt" || has(Ljos::Core, new))
            }
        }
        // What arranges children is `Ljos.Layout`'s.
        Qt::Quick => {
            let new = rules::new_name(name).unwrap_or(name);
            if !has(Ljos::Ui, new) && has(Ljos::Layout, new) {
                (Ljos::Layout, true)
            } else {
                (Ljos::Ui, has(Ljos::Ui, new))
            }
        }
        Qt::Controls => (controls, has(controls, name)),
        other => {
            let ljos = other.lowers_to();
            (ljos, has(ljos, name))
        }
    }
}

/// Whether `uri` is a Ljós module the pass writes for one of Qt's.
pub(crate) fn written(uri: &str) -> bool {
    ROWS.iter().any(|row| row.lowers_to.uri() == uri)
}

/// Every Qt module the pass lowers.
pub(crate) const ROWS: &[Row] = &[
    Row {
        uri: "QtQuick",
        qt: Qt::Quick,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::Always,
        lowers_to: Ljos::Ui,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQml",
        qt: Qt::Qml,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::Always,
        lowers_to: Ljos::Core,
        takes_the_line: true,
        names_types: true,
    },
    // Its models are `Ljos.Models`'.
    Row {
        uri: "QtQml.Models",
        qt: Qt::Models,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::No,
        lowers_to: Ljos::Models,
        takes_the_line: true,
        names_types: false,
    },
    // Its line layouts are lowered to Ljós's arrangement (`arrange`); its
    // other types keep the file.
    Row {
        uri: "QtQuick.Layouts",
        qt: Qt::Layouts,
        under_name: UnderName::IsAnother,
        styled: false,
        described: Described::WhereImported,
        lowers_to: Ljos::Layout,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Ui` has its types as they are.
    Row {
        uri: "QtQuick.Shapes",
        qt: Qt::Shapes,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WhereImported,
        lowers_to: Ljos::Ui,
        takes_the_line: false,
        names_types: true,
    },
    // `Ljos.Ui` has its types as they are.
    Row {
        uri: "QtQuick.Effects",
        qt: Qt::Effects,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WhereImported,
        lowers_to: Ljos::Ui,
        takes_the_line: false,
        names_types: true,
    },
    // `Ljos.Ui` has its `VectorImage` as it is.
    Row {
        uri: "QtQuick.VectorImage",
        qt: Qt::VectorImage,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WhereImported,
        lowers_to: Ljos::Ui,
        takes_the_line: false,
        names_types: true,
    },
    // Its types are QtQuick's, and `Ljos.Ui` has them.
    Row {
        uri: "QtQuick.Window",
        qt: Qt::Window,
        under_name: UnderName::IsAnother,
        styled: false,
        described: Described::No,
        lowers_to: Ljos::Ui,
        takes_the_line: false,
        names_types: false,
    },
    // Ljós's controls are Basic's; `QtQuick.Controls` is the style the
    // program starts with, which may be another.
    Row {
        uri: "QtQuick.Controls",
        qt: Qt::Controls,
        under_name: UnderName::Drops,
        styled: true,
        described: Described::WithLjos,
        lowers_to: Ljos::Controls,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick.Controls.Basic",
        qt: Qt::Controls,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Controls,
        takes_the_line: true,
        names_types: true,
    },
    // Its file, folder, colour, font and message dialogs are
    // `Ljos.Controls.Basic`'s, so its import is one of the controls'.
    Row {
        uri: QT_DIALOGS,
        qt: Qt::Dialogs,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Controls,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Models` has the chooser, the table and tree models, the XML
    // model and the folder model as they are (docs/DIALECT.md §4.8): the
    // last of their imports takes its line.
    Row {
        uri: "Qt.labs.qmlmodels",
        qt: Qt::QmlModels,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Models,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQml.XmlListModel",
        qt: Qt::XmlListModel,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Models,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "Qt.labs.folderlistmodel",
        qt: Qt::FolderListModel,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Models,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Media` has its types as they are, on a line of its own.
    Row {
        uri: "QtMultimedia",
        qt: Qt::Multimedia,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Media,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Net` has `NetworkInformation` and the socket as they are, on
    // one line of its own: the last of the two imports' takes it.
    Row {
        uri: "QtNetwork",
        qt: Qt::Network,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Net,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtWebSockets",
        qt: Qt::WebSockets,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Net,
        takes_the_line: true,
        names_types: true,
    },
    // The modules of what Qt has in add-ons that Ljós's API has under
    // Qt's names, each on a line of its own: `Ljos.Timeline`,
    // `Ljos.LocalStorage`, `Ljos.Lottie`, `Ljos.Positioning` and
    // `Ljos.Particles` have their module's types as they are, and
    // `Ljos.Platform` `QtCore`'s settings, paths and permissions beside
    // Ljós's own `NotificationPermission`.
    Row {
        uri: "QtQuick.Timeline",
        qt: Qt::Timeline,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Timeline,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick.LocalStorage",
        qt: Qt::LocalStorage,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::LocalStorage,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "Qt.labs.lottieqt",
        qt: Qt::Lottie,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Lottie,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtPositioning",
        qt: Qt::Positioning,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Positioning,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick.Particles",
        qt: Qt::Particles,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Particles,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtCore",
        qt: Qt::Core,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Platform,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Platform.Menus` has its menus as they are, apart from
    // `Ljos.Platform`: a file that imports that for its settings would find
    // this `Menu` before the control.
    Row {
        uri: "Qt.labs.platform",
        qt: Qt::LabsPlatform,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::PlatformMenus,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Core` has its `Synchronizer` as it is: the import takes
    // `Ljos.Core`'s line, as `QtQml`'s does.
    Row {
        uri: "Qt.labs.synchronizer",
        qt: Qt::Synchronizer,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Core,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Sensors` has its types as they are, on a line of its own.
    Row {
        uri: "QtSensors",
        qt: Qt::Sensors,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Sensors,
        takes_the_line: true,
        names_types: true,
    },
    // `Ljos.Pdf` has the document, its models and the viewers as they are,
    // on a line of its own.
    Row {
        uri: "QtQuick.Pdf",
        qt: Qt::Pdf,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Pdf,
        takes_the_line: true,
        names_types: true,
    },
    // The `Ljos.Scene3D` family has Qt's 3D modules' types as they are,
    // each module on a line of its own.
    Row {
        uri: "QtQuick3D",
        qt: Qt::Quick3D,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3D,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick3D.Helpers",
        qt: Qt::Quick3DHelpers,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3DHelpers,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick3D.Particles3D",
        qt: Qt::Particles3D,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3DParticles,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick3D.Physics",
        qt: Qt::Physics3D,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3DPhysics,
        takes_the_line: true,
        names_types: true,
    },
    Row {
        uri: "QtQuick3D.Effects",
        qt: Qt::Effects3D,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3DEffects,
        takes_the_line: true,
        names_types: true,
    },
    // `RuntimeLoader` is `Ljos.Scene3D`'s, as it is: the import takes
    // a line of its own, which a file importing `QtQuick3D` too has once.
    Row {
        uri: "QtQuick3D.AssetUtils",
        qt: Qt::AssetUtils3D,
        under_name: UnderName::Drops,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Scene3D,
        takes_the_line: true,
        names_types: true,
    },
    // Qt's Material style by name is Ljós's: its controls are
    // `Ljos.Controls.Material`'s, and its attached theme the one an item
    // sets there for what is in it (`rules::controls::Look`). Under a
    // name it is kept: what it names through the name would be two
    // modules' once lowered.
    Row {
        uri: QT_MATERIAL,
        qt: Qt::Material,
        under_name: UnderName::IsAnother,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Material,
        takes_the_line: true,
        names_types: true,
    },
    // Qt's Universal style by name is Ljós's: its controls are
    // `Ljos.Controls.Universal`'s, drawn from the appearance an item sets
    // for what is in it (`rules::controls::Look`). Under a name it is
    // kept, as Material's is.
    Row {
        uri: QT_UNIVERSAL,
        qt: Qt::Universal,
        under_name: UnderName::IsAnother,
        styled: false,
        described: Described::WithLjos,
        lowers_to: Ljos::Universal,
        takes_the_line: true,
        names_types: true,
    },
    // Qt's other styles by name are Ljós's looks of the same name (#1273).
    // None has an attached theme of its own: what a file asks of them is
    // `Appearance`'s, which every look reads. Under a name each is kept,
    // as Material's is.
    by_name("QtQuick.Controls.Fusion", Qt::Fusion, Ljos::Fusion),
    by_name("QtQuick.Controls.macOS", Qt::MacOs, Ljos::MacOs),
    by_name("QtQuick.Controls.iOS", Qt::Ios, Ljos::Ios),
    by_name("QtQuick.Controls.Windows", Qt::Windows, Ljos::Windows),
    by_name(
        "QtQuick.Controls.FluentWinUI3",
        Qt::FluentWinUI3,
        Ljos::Fluent,
    ),
];

/// The row of a Qt style imported by name whose controls are the Ljós look
/// `ljos`'s.
const fn by_name(uri: &'static str, qt: Qt, ljos: Ljos) -> Row {
    Row {
        uri,
        qt,
        under_name: UnderName::IsAnother,
        styled: false,
        described: Described::WithLjos,
        lowers_to: ljos,
        takes_the_line: true,
        names_types: true,
    }
}

/// Qt's modules that Ljós's API has nothing of yet, with what it lacks:
/// what a program that imports one waits for.
const NOT_IN_LJOS: &[(&str, &str)] = &[("QtLocation", "module for maps")];

/// What Ljós's API lacks of the Qt module `uri`, when it has nothing of it.
pub(crate) fn missing(uri: &str) -> Option<&'static str> {
    NOT_IN_LJOS
        .iter()
        .find(|(qt, _)| *qt == uri)
        .map(|(_, missing)| *missing)
}

/// Whether `uri` names one of the toolkit's modules, Qt's or Ljós's, as
/// against one of the program's own. Every module Qt ships is under `Qt`
/// (`QtQuick`, `QtQuick3D`, `Qt.labs.platform`, `Qt5Compat.…`), so this is
/// read off the name, not off the type table: it answers the same where the
/// table is left out (`LJOS_QT_TYPES=none`).
pub(crate) fn is_toolkit_s(uri: &str) -> bool {
    let first = uri.split('.').next().unwrap_or(uri);
    first == "Ljos"
        || first == "Qt"
        || first.strip_prefix("Qt").is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

/// The Qt module `uri`, when it is one a style is built from
/// (`QtQuick.Templates`, `QtQuick.Controls.impl`, a style's `impl`) and the
/// table describes it. Ljós's API has nothing of it, so a lowered file
/// imports it as it is written, and its types keep Qt's names there, as
/// the checker reads them in a `.ljos` file (docs/DIALECT.md §4.14,
/// §4.23).
pub(crate) fn as_written(uri: &str) -> Option<&'static Module> {
    let built_from = uri == "QtQuick.Templates"
        || (uri.starts_with("QtQuick.Controls.") && uri.ends_with(".impl"));
    if !built_from || row(uri).is_some() {
        return None;
    }
    qt_types::module(uri)
}

/// The row of the module `uri`, when the pass lowers it.
/// `import QtQuick.Controls` where its controls are Material's: the
/// program starts with Material, or the file imports Material's after it.
/// Its types are those of `QtQuick.Controls`, and its line Ljós's Material.
pub(crate) static CONTROLS_AS_MATERIAL: Row = Row {
    uri: "QtQuick.Controls",
    qt: Qt::Controls,
    under_name: UnderName::Drops,
    styled: false,
    described: Described::WithLjos,
    lowers_to: Ljos::Material,
    takes_the_line: true,
    names_types: true,
};

pub(crate) fn row(uri: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.uri == uri)
}

/// The Qt modules a type name is looked up in, in the order the pass looks.
/// Of those in one group, the type is that of the last imported that has
/// it. `QtQuick`'s, with `QtQml`'s, are last, and known whether the file
/// imports `QtQuick` or not. Qt's 3D scenes have a `Camera` as its media
/// do and a `Material` as Material's style does, and `Qt.labs.platform` a
/// `Menu` as the controls do: those modules are one group, so a file that
/// imports two of them names the one it imports last, as Qt does
/// (`QtQuick.Controls` with no style named comes before them all), and is
/// kept where the lowered file would name the other.
pub(crate) const LOOKED_UP: &[&[Qt]] = &[
    &[Qt::Layouts],
    &[
        Qt::Controls,
        Qt::Dialogs,
        Qt::Material,
        Qt::Multimedia,
        Qt::Quick3D,
        Qt::Quick3DHelpers,
        Qt::Particles3D,
        Qt::Physics3D,
        Qt::Effects3D,
        Qt::AssetUtils3D,
        Qt::LabsPlatform,
        Qt::Universal,
        Qt::Fusion,
        Qt::MacOs,
        Qt::Ios,
        Qt::Windows,
        Qt::FluentWinUI3,
    ],
    &[Qt::Shapes, Qt::Effects, Qt::VectorImage],
    &[Qt::QmlModels, Qt::XmlListModel, Qt::FolderListModel],
    &[Qt::Network, Qt::WebSockets],
    &[Qt::Timeline],
    &[Qt::LocalStorage],
    &[Qt::Lottie],
    &[Qt::Positioning],
    &[Qt::Particles],
    &[Qt::Core],
    &[Qt::Sensors],
    &[Qt::Pdf],
    &[Qt::Synchronizer],
    &[Qt::Quick],
];

/// The descriptions of the modules the pass reads, Qt's and Ljós's, and
/// what the file does with each Ljós module.
pub(crate) struct Modules {
    qt: [Option<&'static Module>; Qt::COUNT],
    ljos: [Option<&'static Module>; Ljos::ALL.len()],
    /// Which of the file's imports (the pass's `imports`) each Ljós
    /// module's line is: an import of the project after it is found before
    /// Ljós's type.
    lines: [Option<usize>; Ljos::ALL.len()],
    /// Whether one of the file's Qt imports lowers to each, rather than
    /// sharing another's line.
    lowered_to: [bool; Ljos::ALL.len()],
    /// Whether the file names a type of each, which it imports then.
    named: [Cell<bool>; Ljos::ALL.len()],
    quick: &'static Module,
    qml: &'static Module,
    ui: &'static Module,
}

impl Modules {
    /// What every file needs described before its imports are read, or the
    /// module that is not.
    pub(crate) fn new() -> Result<Modules, &'static str> {
        let read = |uri: &'static str| qt_types::module(uri).ok_or(uri);
        // Ljós's first, as the pass has always said which it lacks.
        let (ui, core, layout) = (read(MODULE)?, read(CORE)?, read(LAYOUT)?);
        let (quick, qml) = (read("QtQuick")?, read("QtQml")?);
        let mut modules = Modules {
            qt: [None; Qt::COUNT],
            ljos: [None; Ljos::ALL.len()],
            lines: [None; Ljos::ALL.len()],
            lowered_to: [false; Ljos::ALL.len()],
            named: Default::default(),
            quick,
            qml,
            ui,
        };
        modules.qt[Qt::Quick as usize] = Some(quick);
        modules.qt[Qt::Qml as usize] = Some(qml);
        modules.ljos[Ljos::Ui as usize] = Some(ui);
        modules.ljos[Ljos::Core as usize] = Some(core);
        modules.ljos[Ljos::Layout as usize] = Some(layout);
        Ok(modules)
    }

    pub(crate) fn quick(&self) -> &'static Module {
        self.quick
    }

    pub(crate) fn qml(&self) -> &'static Module {
        self.qml
    }

    pub(crate) fn ui(&self) -> &'static Module {
        self.ui
    }

    /// Every Qt module the pass has read.
    pub(crate) fn read_qt(&self) -> impl Iterator<Item = &'static Module> + '_ {
        self.qt.iter().flatten().copied()
    }

    /// Qt's description of `qt`, where the pass has read it.
    pub(crate) fn qt(&self, qt: Qt) -> Option<&'static Module> {
        self.qt[qt as usize]
    }

    /// Ljós's description of `ljos`, where the pass has read it.
    pub(crate) fn ljos(&self, ljos: Ljos) -> Option<&'static Module> {
        self.ljos[ljos as usize]
    }

    /// Reads what `row` says of an import of its module. The first import
    /// of a module is the one whose description is kept. `Err` when the
    /// file is kept for want of one.
    pub(crate) fn read(&mut self, row: &Row) -> Result<(), Cause> {
        let qt = &mut self.qt[row.qt as usize];
        match row.described {
            Described::Always | Described::No => {}
            Described::WhereImported => {
                if qt.is_none() {
                    *qt = qt_types::module(row.uri);
                }
            }
            Described::WithLjos => {
                // A module Ljós builds in another of its own
                // (`QtQuick3D.AssetUtils`'s `RuntimeLoader`, `QtQuick3D`'s)
                // is described by that one where Qt's table is not read;
                // only the types built so are looked up in it.
                let (Some(described), Some(ljos)) = (
                    qt_types::module(row.uri)
                        .or_else(|| qt_types::module(qt_types::builds_elsewhere(row.uri)?)),
                    qt_types::module(row.lowers_to.uri()),
                ) else {
                    return Err(Cause::NoPairedDescription {
                        uri: row.uri.to_owned(),
                        ljos: row.lowers_to.uri(),
                    });
                };
                qt.get_or_insert(described);
                self.ljos[row.lowers_to as usize] = Some(ljos);
            }
        }
        Ok(())
    }

    /// Says that the import `at` of the file's imports lowers to `ljos`,
    /// and so may take its line.
    pub(crate) fn imported(&mut self, ljos: Ljos, at: usize) {
        self.lowered_to[ljos as usize] = true;
        let line = &mut self.lines[ljos as usize];
        if line.is_none() || !ljos.first_takes_the_line() {
            *line = Some(at);
        }
    }

    /// Gives each Ljós module no Qt import lowers to the line of the one it
    /// shares, once the imports are read.
    pub(crate) fn share_lines(&mut self) {
        for ljos in Ljos::ALL {
            if let Some(shared) = ljos.shares() {
                let line = self.lines[ljos as usize].or(self.lines[shared as usize]);
                self.lines[ljos as usize] = line;
            }
        }
    }

    /// Which of the file's imports `ljos`'s line is.
    pub(crate) fn line(&self, ljos: Ljos) -> Option<usize> {
        self.lines[ljos as usize]
    }

    /// Says that the file names a type of `ljos`'s.
    pub(crate) fn names(&self, ljos: Ljos) {
        self.named[ljos as usize].set(true);
    }

    /// Which of Ljós's modules the file names a type of, so far: what
    /// [`restore`](Self::restore) puts back after a look that names none.
    pub(crate) fn named_so_far(&self) -> [bool; Ljos::ALL.len()] {
        std::array::from_fn(|index| self.named[index].get())
    }

    pub(crate) fn restore(&self, named: [bool; Ljos::ALL.len()]) {
        for (flag, was) in self.named.iter().zip(named) {
            flag.set(was);
        }
    }

    /// Whether the file names a type of `ljos`'s.
    pub(crate) fn is_named(&self, ljos: Ljos) -> bool {
        self.named[ljos as usize].get()
    }

    /// The Ljós module the lowered file imports that has the type `name`,
    /// in the order the lowered file's imports would find it. `imports`
    /// says which the file imports itself. `Ljos.Core` counts only once the
    /// lowered file is known to import it ([`imports_core`](Self::imports_core));
    /// `waits` is true when it alone has `name` but is not known to yet.
    pub(crate) fn ljos_with(
        &self,
        name: &str,
        imports: impl Fn(Ljos) -> bool,
    ) -> (Option<Ljos>, bool) {
        let first = |core: bool| {
            Ljos::ALL
                .into_iter()
                .filter(|ljos| core || *ljos != Ljos::Core)
                .find(|ljos| {
                    self.ljos(*ljos)
                        .is_some_and(|m| m.type_named(name).is_some())
                })
        };
        if self.imports_core(&imports) {
            (first(true), false)
        } else {
            (first(false), first(true) == Some(Ljos::Core))
        }
    }

    /// Whether the lowered file imports `Ljos.Core`: a Qt import lowers to
    /// it (`QtQml`, `Qt.labs.synchronizer`), the file imports it itself
    /// (`imports`), or it names one of Core's types. Every file is read
    /// with Core's types, but one that imports only `QtQuick` and names
    /// none of them has no `Ljos.Core` once lowered, so a file of the
    /// project that Core has a type of the name of is still found. What the
    /// file names is known only once it is all read, so a name that only
    /// Core has waits for then ([`Scope::core_waits`](crate::scope::Scope)).
    pub(crate) fn imports_core(&self, imports: impl Fn(Ljos) -> bool) -> bool {
        self.lowered_to[Ljos::Core as usize] || imports(Ljos::Core) || self.is_named(Ljos::Core)
    }

    /// The type `name` of a Qt module the pass has read, of the first of
    /// `qts` that has it.
    pub(crate) fn qt_type(&self, qts: &[Qt], name: &str) -> Option<&'static qt_types::Type> {
        qts.iter()
            .find_map(|qt| self.qt(*qt).and_then(|m| m.type_named(name)))
    }
}

/// Where an import of Qt's line goes in the lowered file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// It takes the line of this Ljós module.
    Takes(Ljos),
    /// It is emptied: another's line has what it imports.
    Emptied,
}

/// What becomes of each Qt import's line, in the order written: for each
/// Ljós module, the one import that lowers to it and takes its line (the
/// last, or for the controls the first), and every other emptied.
pub(crate) fn lines(imports: &[&Row]) -> Vec<Line> {
    let taker = |ljos: Ljos| {
        let mut taking = imports
            .iter()
            .enumerate()
            .filter(|(_, row)| row.takes_the_line && row.lowers_to == ljos)
            .map(|(at, _)| at);
        if ljos.first_takes_the_line() {
            taking.next()
        } else {
            taking.next_back()
        }
    };
    let takers: Vec<(Ljos, Option<usize>)> = Ljos::ALL.iter().map(|l| (*l, taker(*l))).collect();
    (0..imports.len())
        .map(
            |at| match takers.iter().find(|(_, taker)| *taker == Some(at)) {
                Some((ljos, _)) => Line::Takes(*ljos),
                None => Line::Emptied,
            },
        )
        .collect()
}

/// The text of the line that has `pragma Scripts: JavaScript` and the Ljós
/// modules with no line of their own: `QtQuick`'s, else `QtQml`'s, else
/// that of the first import that takes a line (`carrier`'s). `own`
/// says which Ljós modules a Qt import's line is, `named` which the file
/// names a type of, `imported` which the file imports itself, and so has
/// its line already.
pub(crate) fn shared_line(
    carrier: Ljos,
    own: impl Fn(Ljos) -> bool,
    named: impl Fn(Ljos) -> bool,
    imported: impl Fn(Ljos) -> bool,
) -> String {
    let mut line = crate::JAVASCRIPT.to_owned();
    for ljos in Ljos::ALL {
        if imported(ljos) {
            continue;
        }
        if ljos == carrier || (!own(ljos) && named(ljos) && ljos.shares().is_some()) {
            line.push_str("; import ");
            line.push_str(ljos.uri());
        }
    }
    line
}

#[cfg(test)]
mod tests;
