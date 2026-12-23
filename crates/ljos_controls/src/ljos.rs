//! `Ljos.Controls.Basic`: the controls of Ljós's own API as Qt's Basic
//! style draws them (docs/DIALECT.md §4.16). `Ljos.Controls` is the same
//! controls in Ljós's own style ([`crate::ljos_style`]).
//!
//! The module grows a slice at a time, and a control is in it only once
//! the compat pass can lower a file of Qt's that uses it. Each is the
//! Basic style's control as `QtQuick.Controls` has it, the same file under
//! the same name: a file in Ljós's API and the Qt file it was lowered from
//! make the same objects, drawn the same. The file, folder, colour, font
//! and message dialogs are `QtQuick.Dialogs`' own types under a second
//! name. What the module has decides what
//! the pass lowers (`qml_compat`, through `ljos.txt`), so a control added
//! here is one a file of Qt's may now be lowered with.

use ljos_engine::{Engine, LjosType, MetaObject, MetaRef, Version};
use ljos_platform::{ColorDialog, FileDialog, FolderDialog, FontDialog, MessageDialog};

use crate::style::BASIC;
use crate::util;
use crate::{
    Action, ActionGroup, ButtonGroup, Calendar, CalendarModel, ContextMenu, Control, Overlay,
    SplitHandle,
};

/// The module's name, as a file imports it.
pub const MODULE: &str = "Ljos.Controls.Basic";

/// The controls the module has that the Basic style draws.
pub const DRAWN: &[&str] = &[
    "AbstractButton",
    "ApplicationWindow",
    "BusyIndicator",
    "Button",
    "CheckBox",
    "CheckDelegate",
    "ComboBox",
    "Container",
    "Control",
    "DayOfWeekRow",
    "DelayButton",
    "Dial",
    "Dialog",
    "DialogButtonBox",
    "DoubleSpinBox",
    "Drawer",
    "Frame",
    "GroupBox",
    "HorizontalHeaderView",
    "HorizontalHeaderViewDelegate",
    "ItemDelegate",
    "Label",
    "Menu",
    "MenuBar",
    "MenuBarItem",
    "MenuItem",
    "MenuSeparator",
    "MonthGrid",
    "Page",
    "PageIndicator",
    "Pane",
    "Popup",
    "ProgressBar",
    "RadioButton",
    "RadioDelegate",
    "RangeSlider",
    "RoundButton",
    "ScrollBar",
    "ScrollIndicator",
    "ScrollView",
    "SearchField",
    "SelectionRectangle",
    "Slider",
    "SpinBox",
    "SplitView",
    "StackView",
    "SwipeDelegate",
    "SwipeView",
    "Switch",
    "SwitchDelegate",
    "TabBar",
    "TabButton",
    "TableViewDelegate",
    "TextArea",
    "TextField",
    "ToolBar",
    "ToolButton",
    "ToolSeparator",
    "ToolTip",
    "TreeViewDelegate",
    "Tumbler",
    "VerticalHeaderView",
    "VerticalHeaderViewDelegate",
    "WeekNumberColumn",
];

/// The directory of the controls Ljos.Controls has that the Basic style
/// has none of, drawn as Basic would: a file moves between the two
/// modules by its import alone.
pub const OWN_BASIC: &str = "Ljos/Controls/Basic";

/// The templates the module has: they draw nothing, so they are the same
/// types in every style. `Overlay` is what a popup attaches to reach its
/// window's overlay (`parent: Overlay.overlay`). An `Action` and its
/// `ActionGroup` are what a menu item or a button does; `SplitHandle` is
/// what a `SplitView`'s handle attaches; `Calendar` and its
/// `CalendarModel` are the months a calendar's grid shows; `ContextMenu`
/// attaches the menu an item opens on a secondary press.
///
/// An `AbstractButton` and a `Container` draw nothing either, but take
/// their size from the parts an author gives them, as `Control` does:
/// that is Basic's file to say, so they are in [`DRAWN`]. As types they
/// are still the templates: any button is an `AbstractButton`.
pub const TEMPLATES: &[fn() -> &'static MetaObject] = &[
    ButtonGroup::static_meta,
    Overlay::static_meta,
    Action::static_meta,
    ActionGroup::static_meta,
    SplitHandle::static_meta,
    Calendar::static_meta,
    CalendarModel::static_meta,
    ContextMenu::static_meta,
];

/// What the module calls the template every control is built on: its own
/// `Control` is a styled one that sizes by its content, as Qt's is, and a
/// `Button` is no such `Control`. A property that takes a control of any
/// kind is of this type (docs/DIALECT.md §4.16).
pub const BASE: &str = "AbstractControl";

/// Registers the templates of [`TEMPLATES`] and the base of every control
/// in `module`.
pub(crate) fn register_templates(engine: &Engine, module: &str, version: Version) {
    for meta in TEMPLATES {
        engine.register_type(module, version, MetaRef::Static(meta()));
    }
    engine.register_type_as(
        module,
        version,
        BASE,
        MetaRef::Static(Control::static_meta()),
    );
    // Every look's module has `Appearance`, so a file names it by the
    // look it imports alone.
    crate::appearance::register_in(engine, module);
}

pub(crate) fn register(engine: &Engine, basic: &[String], own_basic: &[String]) {
    let version = Version::new(1, 0);
    register_templates(engine, MODULE, version);
    // QtQuick.Dialogs' own, as they are: the system's dialog when it has
    // one, else the one ljos_platform draws.
    for meta in [
        FileDialog::static_meta(),
        FolderDialog::static_meta(),
        ColorDialog::static_meta(),
        FontDialog::static_meta(),
        MessageDialog::static_meta(),
    ] {
        engine.register_type(MODULE, version, MetaRef::Static(meta));
    }
    for name in DRAWN {
        // A twin that adds Ljos.Controls' members to Basic's control (its
        // TabButton's `iconName`) stands in for it.
        if own_basic.iter().any(|n| n == name) {
            continue;
        }
        if !basic.iter().any(|n| n == name) {
            // The style's build said why; `register` warns of it.
            continue;
        }
        if let Err(err) = engine.register_file_type(MODULE, version, &format!("{BASIC}/{name}")) {
            util::warn(engine, format!("{MODULE}.{name}: {err}"));
        }
    }
    for name in own_basic {
        let key = format!("{OWN_BASIC}/{name}");
        if let Err(err) = engine.register_file_type(MODULE, version, &key) {
            util::warn(engine, format!("{MODULE}.{name}: {err}"));
        }
    }
}
