//! Attached types that a device's programs set and read but that nothing
//! on a device acts on yet: `Accessible`. A device has no assistive
//! technology to tell, so what a program says of its items is held, for
//! a later reader (a screen reader over a serial line, a test), and its
//! actions are signals a program can emit itself.

use alloc::vec;

use ljos_engine::{Atom, Engine, LjosObject, ObjectId, ljos_impl};

/// The `Role` keys, with Qt's numbers (`QAccessible::Role`), so a role a
/// program writes reads the same as on the desktop.
const ROLES: &[(&str, i32)] = &[
    ("NoRole", 0x00),
    ("TitleBar", 0x01),
    ("MenuBar", 0x02),
    ("ScrollBar", 0x03),
    ("Grip", 0x04),
    ("Sound", 0x05),
    ("Cursor", 0x06),
    ("Caret", 0x07),
    ("AlertMessage", 0x08),
    ("Window", 0x09),
    ("Client", 0x0A),
    ("PopupMenu", 0x0B),
    ("MenuItem", 0x0C),
    ("ToolTip", 0x0D),
    ("Application", 0x0E),
    ("Document", 0x0F),
    ("Pane", 0x10),
    ("Chart", 0x11),
    ("Dialog", 0x12),
    ("Border", 0x13),
    ("Grouping", 0x14),
    ("Separator", 0x15),
    ("ToolBar", 0x16),
    ("StatusBar", 0x17),
    ("Table", 0x18),
    ("ColumnHeader", 0x19),
    ("RowHeader", 0x1A),
    ("Column", 0x1B),
    ("Row", 0x1C),
    ("Cell", 0x1D),
    ("Link", 0x1E),
    ("HelpBalloon", 0x1F),
    ("Assistant", 0x20),
    ("List", 0x21),
    ("ListItem", 0x22),
    ("Tree", 0x23),
    ("TreeItem", 0x24),
    ("PageTab", 0x25),
    ("PropertyPage", 0x26),
    ("Indicator", 0x27),
    ("Graphic", 0x28),
    ("StaticText", 0x29),
    ("EditableText", 0x2A),
    ("Button", 0x2B),
    ("PushButton", 0x2B),
    ("CheckBox", 0x2C),
    ("RadioButton", 0x2D),
    ("ComboBox", 0x2E),
    ("ProgressBar", 0x30),
    ("Dial", 0x31),
    ("HotkeyField", 0x32),
    ("Slider", 0x33),
    ("SpinBox", 0x34),
    ("Canvas", 0x35),
    ("Animation", 0x36),
    ("Equation", 0x37),
    ("ButtonDropDown", 0x38),
    ("ButtonMenu", 0x39),
    ("ButtonDropGrid", 0x3A),
    ("Whitespace", 0x3B),
    ("PageTabList", 0x3C),
    ("Clock", 0x3D),
    ("Splitter", 0x3E),
    ("LayeredPane", 0x80),
    ("Terminal", 0x81),
    ("Desktop", 0x82),
    ("Paragraph", 0x83),
    ("WebDocument", 0x84),
    ("Section", 0x85),
    ("Notification", 0x86),
    ("Switch", 0x87),
    ("ColorChooser", 0x404),
    ("Footer", 0x40E),
    ("Form", 0x410),
    ("Heading", 0x414),
    ("Note", 0x41B),
    ("ComplementaryContent", 0x42C),
    ("BlockQuote", 0x431),
    ("AlertDialog", 0xF000),
    ("Banner", 0xF001),
    ("Main", 0xF002),
    ("Navigation", 0xF003),
    ("ContentInfo", 0xF004),
    ("Search", 0xF005),
    ("UserRole", 0xFFFF),
];

fn accessible_enums() -> crate::EnumTable {
    vec![
        ("Role", crate::keys(ROLES)),
        (
            "AnnouncementPoliteness",
            crate::keys(&[("Polite", 0), ("Assertive", 1)]),
        ),
    ]
}

/// `Accessible`: only ever used attached, as `Accessible.name`, and for
/// its role keys, as `Accessible.Button`.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Accessible",
    attached = AccessibleAttached,
    uncreatable,
    enums = accessible_enums
)]
pub struct Accessible {}

/// What `Accessible.` attaches to an item. The desktop gives a role the
/// states it implies (a check box is checkable); here a role is a number
/// held as it was written.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "AccessibleAttached", enums = accessible_enums)]
pub struct AccessibleAttached {
    #[ljos(notify, enumeration = "Role")]
    pub role: i32,
    #[ljos(notify)]
    pub name: Atom,
    #[ljos(notify)]
    pub description: Atom,
    #[ljos(notify)]
    pub focusable: bool,
    #[ljos(notify)]
    pub focused: bool,
    #[ljos(notify)]
    pub ignored: bool,
    #[ljos(notify)]
    pub modal: bool,
    #[ljos(notify)]
    pub id: Atom,
    #[ljos(notify)]
    pub checkable: bool,
    #[ljos(notify)]
    pub checked: bool,
    #[ljos(notify)]
    pub check_state_mixed: bool,
    #[ljos(notify)]
    pub default_button: bool,
    #[ljos(notify)]
    pub editable: bool,
    #[ljos(notify)]
    pub multi_line: bool,
    #[ljos(notify)]
    pub password_edit: bool,
    #[ljos(notify)]
    pub pressed: bool,
    #[ljos(notify)]
    pub read_only: bool,
    #[ljos(notify)]
    pub search_edit: bool,
    #[ljos(notify)]
    pub selectable: bool,
    #[ljos(notify)]
    pub selectable_text: bool,
    #[ljos(notify)]
    pub selected: bool,
    #[ljos(notify)]
    pub expandable: bool,
    #[ljos(notify)]
    pub expanded: bool,
    #[ljos(notify)]
    pub labelled_by: Option<ObjectId>,
    #[ljos(notify)]
    pub label_for: Option<ObjectId>,
    #[ljos(notify)]
    pub level: i32,
    #[ljos(notify)]
    pub current: bool,
}

#[ljos_impl]
impl AccessibleAttached {
    #[ljos(signal)]
    fn press_action();
    #[ljos(signal)]
    fn toggle_action();
    #[ljos(signal)]
    fn increase_action();
    #[ljos(signal)]
    fn decrease_action();
    #[ljos(signal)]
    fn scroll_up_action();
    #[ljos(signal)]
    fn scroll_down_action();
    #[ljos(signal)]
    fn scroll_left_action();
    #[ljos(signal)]
    fn scroll_right_action();
    #[ljos(signal)]
    fn previous_page_action();
    #[ljos(signal)]
    fn next_page_action();
    #[ljos(signal)]
    fn show_on_screen_action();
}

/// Registers `Accessible` under `QtQuick` and `Ljos.Ui`, and says that a
/// file importing `QtQuick` has `QtQml`'s types (`QtObject`, `Timer`), as
/// on the desktop.
pub fn register_attached(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [Accessible]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Accessible]));
    engine.register_import("QtQuick", "QtQml");
}
