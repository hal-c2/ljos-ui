//! Qt Quick Controls for Ljós.
//!
//! Two layers, as the QML modules have them:
//!
//! - `QtQuick.Templates`: what a control *does*, in Rust. [`Control`]
//!   places a background and a content item and knows how big they want
//!   to be; [`AbstractButton`] is the press, check and click state
//!   machine; [`Pane`] holds other items. A template draws nothing.
//! - `QtQuick.Controls` (and `QtQuick.Controls.Basic`): what a control
//!   *looks like*, in QML. Each type is a file of the Basic style under
//!   `qml/`, written from Qt's documentation and from what running Qt
//!   shows (CLEAN_ROOM.md), compiled to IR when this crate is built and
//!   embedded, so that nothing parses QML at run time.
//!
//! [`register`] adds both to an engine that already has `QtQuick`.
//!
//! Behaviour is specified in `features/controls/`.

mod a11y;
mod action;
mod action_group;
pub mod appearance;
mod bars;
mod built;
mod button;
mod calendar;
mod combobox;
mod container;
mod containers;
mod context_menu;
mod control;
mod delay_button;
mod delegates;
pub mod desktop_font;
mod dial;
mod dialog;
mod focus;
mod group;
mod header_view;
mod icon_label;
mod icon_theme;
mod inherit;
mod label;
pub mod ljos;
pub mod ljos_style;
pub mod look_scope;
mod looks;
pub mod material_scope;
mod menu;
mod menu_bar;
mod page_indicator;
mod parts;
mod platform_menu;
mod popup;
mod popup_list;
pub mod registration;
mod rows;
mod scroll_bar;
mod scroll_view;
mod search_field;
mod selection_rectangle;
mod slider;
mod spin_box;
mod split_view;
mod stack_view;
mod style;
mod style_font;
pub mod style_kit;
mod swipe_delegate;
mod swipe_view;
pub mod system_menu;
pub mod system_toolbar;
mod tab_bar;
mod taking;
mod text_area;
mod text_control;
mod text_field;
mod ticker;
mod tooltip;
mod tumbler;
mod util;
mod value_controls;
mod window;
mod xdg_icons;

use ljos_engine::{Engine, LjosType, MetaRef, Version};

pub use action::Action;
pub use action_group::{ActionGroup, ActionGroupAttached};
pub use bars::{BusyIndicator, ProgressBar, ToolSeparator};
pub use built::check_style;
pub use button::display as button_display;
pub use button::{AbstractButton, Button, CheckBox, Icon, RadioButton, Switch, ToolButton};
pub use calendar::{Calendar, CalendarModel, DayOfWeekRow, MonthGrid, WeekNumberColumn};
pub use combobox::{ComboBox, ItemDelegate};
pub use container::Container;
pub use containers::{Frame, GroupBox, Page, Pane, ToolBar};
pub use context_menu::{ContextMenu, ContextMenuAttached};
pub use control::Control;
pub use delay_button::{DelayButton, RoundButton};
pub use delegates::{CheckDelegate, RadioDelegate, SwitchDelegate, TreeViewDelegate};
pub use dial::Dial;
pub use dialog::{Dialog, DialogButtonBox, DialogButtonBoxAttached};
pub use group::{ButtonGroup, ButtonGroupAttached};
pub use header_view::{
    HeaderViewBase, HeaderViewDelegate, HorizontalHeaderView, TableViewDelegate, VerticalHeaderView,
};
pub use icon_theme::{DrawIcon, set_icon_theme};
pub use inherit::{application_font, set_application_font};
pub use label::Label;
pub use ljos_quick::Palette;
pub use menu::{Menu, MenuItem, MenuSeparator};
pub use menu_bar::{MenuBar, MenuBarItem};
pub use page_indicator::PageIndicator;
pub use platform_menu::{PlatformMenu, PlatformMenuBar, PlatformMenuItem, PlatformMenuSeparator};
pub use popup::{
    Drawer, Overlay, OverlayAttached, Popup, PopupAnchors, item_popup, popup_closes_at, popup_item,
};
pub use scroll_bar::{
    ScrollBar, ScrollBarAttached, ScrollIndicator, ScrollIndicatorAttached, scrolled_by_bar,
};
pub use scroll_view::ScrollView;
pub use search_field::SearchField;
pub use selection_rectangle::{SelectionRectangle, SelectionRectangleAttached};
pub use slider::{RangeSlider, RangeSliderNode, Slider};
pub use spin_box::{DoubleSpinBox, SpinBox, SpinButton};
pub use split_view::{SplitHandle, SplitHandleAttached, SplitView, SplitViewAttached};
pub use stack_view::{StackView, StackViewAttached};
pub use style::is_style_url;
pub use swipe_delegate::{SwipeDelegate, SwipeDelegateAttached, SwipeDelegateSwipe};
pub use swipe_view::{SwipeView, SwipeViewAttached};
pub use tab_bar::{TabBar, TabBarAttached, TabButton};
pub use text_area::{TextArea, TextAreaAttached};
pub use text_field::TextField;
pub use tooltip::{ToolTip, ToolTipAttached};
pub use tumbler::{Tumbler, TumblerAttached};
pub use util::CATEGORY;
pub use window::{
    Application, ApplicationState, ApplicationWindow, BackdropSupport, CLOSE_BUTTON, CUSTOMIZE,
    CloseEvent, FRAMELESS, KIND_MASK, MAXIMIZE_BUTTON, MINIMIZE_BUTTON, Modality, ResizeEdges,
    STAYS_ON_BOTTOM, STAYS_ON_TOP, Screen, ScreenAttached, ScreenInfo, ScreenSpec, TitleBarButtons,
    Window, WindowBackdrop, WindowContainer, WindowRequest, WindowShow, WindowSpec, WindowSystem,
    application_reopened, device_pixel_ratio, quit_on_last_window_closed,
    set_application_arguments, set_quit_on_last_window_closed,
};
pub use xdg_icons::{has_xdg_icon_theme, set_xdg_icon_theme, set_xdg_icon_theme_name};

use style::{BASIC, FUSION, MACOS, MATERIAL, StyleLibrary, UNIVERSAL};
pub use style::{BUILT_CONF, MaterialDefaults, set_material_defaults};

/// The modules the style's types are registered in. Qt picks the style
/// behind `QtQuick.Controls` when the application starts; here that URI
/// uses Basic, and explicit style imports use their own libraries.
const CONTROLS: [&str; 6] = [
    "QtQuick.Controls",
    "QtQuick.Controls.Basic",
    "QtQuick.Controls.Material",
    "QtQuick.Controls.Fusion",
    "QtQuick.Controls.Universal",
    // Qt ships the macOS style only on macOS; Ljós has it everywhere,
    // with Basic's look for the controls it does not draw yet.
    "QtQuick.Controls.macOS",
];

/// The module every style of [`CONTROLS`] but Basic is built on.
const BASIC_MODULE: &str = "QtQuick.Controls.Basic";

/// Registers `QtQuick.Templates`, `QtQuick.Controls` and
/// `QtQuick.Controls.Basic`, and `Window` in `QtQuick`. Call it after
/// `ljos_quick::register`; calling it again does nothing.
///
/// It is one part, [`registration::CONTROLS`]: a control's template, its
/// style's file and the popups it opens reach one another through the
/// style's QML, which a build cannot follow type by type, so a program
/// that names a control keeps them all. Ljós's design module and Design
/// Studio's are parts of their own ([`registration::DESIGN`],
/// [`registration::STUDIO`]) it registers after itself. A shaken build
/// registers [`registration::BUILT`] in its place, with only the style
/// files its QML reaches ([`registration::register_built`]).
pub fn register(engine: &Engine) {
    engine.register_part(&registration::CONTROLS);
}

fn register_controls(engine: &Engine) {
    register_natives(engine);
    let (libraries, undecoded) = StyleLibrary::embedded();
    register_styles(engine, libraries, &undecoded, false);
    // Ljós's design module: its transitions are for these popups, so a
    // host that has the controls has it too.
    engine.register_part(&registration::DESIGN);
    // Design Studio's output is built on the controls' modules as often as
    // not, and a host with those can run it.
    engine.register_part(&registration::STUDIO);
}

/// The controls as a shaken build registers them: the same native types,
/// and of the styles only the files of `pack`, the ones the program's QML
/// reaches. Ljós's design module and Design Studio's are registered by
/// the build's own registration when they are reached, as parts of their
/// own.
fn register_built_controls(engine: &Engine, pack: &'static [u8]) {
    register_natives(engine);
    let (libraries, undecoded) = StyleLibrary::from_pack(pack, style::URL_PREFIX);
    register_styles(engine, libraries, &undecoded, true);
}

/// The types of `QtQuick.Templates` and the controls' hooks, which every
/// program that names a control has whichever of its style files it
/// carries.
fn register_natives(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.Templates" 2.15 => [
        Control, AbstractButton, Button, ToolButton, CheckBox, RadioButton, Switch,
        Pane, Frame, GroupBox, ToolBar, Page, Label,
        Action, ButtonGroup, ApplicationWindow,
        Popup, Overlay, Dialog, DialogButtonBox,
        Menu, MenuItem, MenuSeparator, MenuBar, MenuBarItem,
        ToolTip,
        ComboBox, ItemDelegate, ContextMenu,
    ]));
    // Replaces the attached-only `Window` of `ljos_quick` with one that can
    // also be a root; the attached properties are the same type. Ljós's API
    // has it as it is (docs/DIALECT.md §4.14).
    for (uri, version) in [
        ("QtQuick", Version::new(2, 15)),
        ("QtQuick.Window", Version::new(2, 15)),
        (ljos_quick::ljos_ui::MODULE, Version::new(1, 0)),
    ] {
        engine.register_type(uri, version, MetaRef::Static(Window::static_meta()));
    }
    // A file that imports `QtQuick.Window` has what `QtQuick` has.
    engine.register_import("QtQuick.Window", "QtQuick");
    // The button's hooks after the control's: the later registration is
    // the one a button gets.
    inherit::register(engine);
    window::register(engine);
    control::register(engine);
    button::register(engine);
    label::register(engine);
    icon_label::register(engine);
    a11y::register(engine);
    group::register(engine);
    popup::register(engine);
    tooltip::register(engine);
    context_menu::register(engine);
    combobox::register(engine);
    menu_bar::register(engine);
    taking::register(engine);
    // Qt.labs.platform's menus: the system's menu bar, for any window.
    // Ljós's API has them in a module of their own: a `Menu` is a control
    // too, and a file that imports `Ljos.Platform` for its settings must
    // not get this one in its place (docs/DIALECT.md §4.1).
    engine.register_module(ljos_engine::module!("Qt.labs.platform" 1.0 => [
        PlatformMenuBar, PlatformMenu, PlatformMenuItem, PlatformMenuSeparator,
    ]));
    engine.register_module(ljos_engine::module!("Ljos.Platform.Menus" 1.0 => [
        PlatformMenuBar, PlatformMenu, PlatformMenuItem, PlatformMenuSeparator,
    ]));
    system_menu::register(engine);
    system_toolbar::register(engine);
    // Only asked while a reload is tracked (`ljos run --watch`).
    engine.register_migrate::<StackView>();
    parts::register(
        engine,
        &[
            Control::static_meta(),
            Label::static_meta(),
            Popup::static_meta(),
            ApplicationWindow::static_meta(),
            // After what derives from it: the first that fits is the one
            // an object gets.
            Window::static_meta(),
            TextField::static_meta(),
            TextArea::static_meta(),
        ],
    );
    for meta in [
        ScrollBar::static_meta(),
        ScrollIndicator::static_meta(),
        ScrollView::static_meta(),
    ] {
        engine.register_type(
            "QtQuick.Templates",
            Version::new(2, 15),
            MetaRef::Static(meta),
        );
    }
    scroll_bar::register(engine);
    scroll_view::register(engine);
    text_area::register(engine);
    for meta in [
        TextField::static_meta(),
        TextArea::static_meta(),
        SpinBox::static_meta(),
        DoubleSpinBox::static_meta(),
        SearchField::static_meta(),
    ] {
        engine.register_type(
            "QtQuick.Templates",
            Version::new(2, 15),
            MetaRef::Static(meta),
        );
    }
    text_control::register(engine);
    spin_box::register(engine);
    search_field::register(engine);
    value_controls::register(engine);
    header_view::register(engine);
    selection_rectangle::register(engine);
    container::register(engine);
    calendar::register_all(engine);
}

/// The style files of `libraries` and the modules they are registered in.
/// `built` says they are a shaken build's, which carries only the files
/// its QML reaches: a style or a module with none of its files is then
/// what the build left out, not a build script that failed, and is not
/// warned of.
fn register_styles(
    engine: &Engine,
    libraries: std::collections::BTreeMap<String, StyleLibrary>,
    undecoded: &[String],
    built: bool,
) {
    let mut styles = std::collections::HashMap::new();
    for (directory, library) in libraries {
        styles.insert(directory, library.type_names());
        engine.add_component_library(library);
    }
    // For a crate of further styles, which registers its modules over
    // these (`style_kit`).
    engine
        .extension::<style_kit::StyleNames>()
        .0
        .replace(styles.clone());
    style_kit::register_hints(engine);
    for bad in undecoded {
        util::warn(engine, format!("the built-in styles: {bad}"));
    }
    if !built && styles.get(BASIC).is_none_or(Vec::is_empty) {
        util::warn(
            engine,
            "QtQuick.Controls has no types: the Basic style was not compiled when ljos_controls \
             was built (its build script says why)",
        );
    }
    style::register(engine);
    // These two draw nothing: Basic's files only size them by their parts,
    // for every style. As types they stay the templates the controls are
    // built on, so a property that holds any button is an `AbstractButton`.
    // Qt 6.11: a `Button` is refused there and is no `instanceof` it.
    for name in ["AbstractButton", "Container"] {
        engine.file_type_is_its_template(&format!("{BASIC}/{name}"));
    }
    for uri in CONTROLS {
        let directory = match uri {
            "QtQuick.Controls.Material" => MATERIAL,
            "QtQuick.Controls.Fusion" => FUSION,
            "QtQuick.Controls.Universal" => UNIVERSAL,
            "QtQuick.Controls.macOS" => MACOS,
            _ => BASIC,
        };
        // A style is Basic where it draws nothing of its own, as Qt's
        // qmldir of each says with an import of Basic. Said as an import,
        // not only as Basic's files under the style's name, a table of the
        // types (`qt_types`) gives the style what the table that describes
        // Basic has: Qt's, where it is there, which has controls Ljós's
        // Basic has not yet.
        if directory != BASIC {
            engine.register_import(uri, BASIC_MODULE);
        }
        // Types that have no look of their own are the templates.
        for meta in style_kit::LOOKLESS {
            engine.register_type(uri, Version::new(2, 15), MetaRef::Static(meta()));
        }
        // A style holds only the controls it draws differently; the rest
        // are Basic's.
        let own = styles.get(directory).cloned().unwrap_or_default();
        let basic = styles.get(BASIC).cloned().unwrap_or_default();
        let extra = own.iter().filter(|n| !basic.contains(n));
        for name in basic.iter().chain(extra) {
            let from = if own.contains(name) { directory } else { BASIC };
            let key = format!("{from}/{name}");
            match engine.register_file_type(uri, Version::new(2, 15), &key) {
                Ok(()) => style_font::remember(engine, &key, from),
                Err(err) if !built => util::warn(engine, format!("{uri}.{name}: {err}")),
                Err(_) => {}
            }
        }
    }
    // Ljós's own API: the controls of its slice, as Basic draws them, and
    // in Ljós's own style.
    let basic = styles.get(BASIC).map_or(&[][..], Vec::as_slice);
    ljos::register(
        engine,
        basic,
        styles.get(ljos::OWN_BASIC).map_or(&[][..], Vec::as_slice),
    );
    ljos_style::register(
        engine,
        styles
            .get(ljos_style::DIRECTORY)
            .map_or(&[][..], Vec::as_slice),
        styles.get(ljos_style::PARTS).map_or(&[][..], Vec::as_slice),
        basic,
        built,
    );
    // Qt's Universal and Fusion looks in Ljós's API.
    looks::register(engine, &styles, built);
    // The parts a style draws with, for controls that customise it.
    for (uri, directory) in [
        ("QtQuick.Controls.Basic.impl", BASIC),
        ("QtQuick.Controls.Fusion.impl", FUSION),
    ] {
        let parts = format!("{directory}/impl");
        for name in styles.get(&parts).cloned().unwrap_or_default() {
            if let Err(err) =
                engine.register_file_type(uri, Version::new(2, 15), &format!("{parts}/{name}"))
            {
                util::warn(engine, format!("{uri}.{name}: {err}"));
            }
        }
    }
    // The viewers of `QtQuick.Pdf`, which is there with `ljos_quick`'s
    // feature, and `Ljos.Pdf`'s under the same names.
    #[cfg(feature = "pdf")]
    for name in styles.get("QtQuick/Pdf").cloned().unwrap_or_default() {
        let key = format!("QtQuick/Pdf/{name}");
        for (uri, version) in [
            ("QtQuick.Pdf", Version::new(5, 0)),
            ("Ljos.Pdf", Version::new(1, 0)),
        ] {
            if let Err(err) = engine.register_file_type(uri, version, &key) {
                util::warn(engine, format!("{uri}.{name}: {err}"));
            }
        }
    }
}
