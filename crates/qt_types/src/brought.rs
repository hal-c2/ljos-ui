//! Which of a module's types are its own, and which it has only because
//! another module comes with it.
//!
//! Qt tells the two apart where two imports have a type of one name, so the
//! resolver and the compat pass ask it here.

use crate::Module;

/// What a style of Qt Quick Controls has no file for, and has from the
/// style it falls back to.
const NO_STYLE_WRITES: &[&str] = &[
    "AbstractButton",
    "Action",
    "ActionGroup",
    "ButtonGroup",
    "Calendar",
    "CalendarModel",
    "Container",
    "ContextMenu",
    "Control",
    "DayOfWeekRow",
    "MonthGrid",
    "Overlay",
    "SplitHandle",
    "TableViewDelegate",
    "WeekNumberColumn",
];

/// What each style leaves to its fallback besides [`NO_STYLE_WRITES`], read
/// from Qt's qmldir files. Ljós's own table lists for a style the types
/// Ljós wrote a file for, which are others.
const STYLES: &[(&str, &[&str])] = &[
    ("QtQuick.Controls.Fusion", &["StackView", "SwipeView"]),
    ("QtQuick.Controls.Imagine", &["TreeViewDelegate"]),
    ("QtQuick.Controls.Material", &[]),
    (
        "QtQuick.Controls.Universal",
        &["SwipeView", "TreeViewDelegate"],
    ),
    (
        "QtQuick.Controls.FluentWinUI3",
        &[
            "Dial",
            "Drawer",
            "HorizontalHeaderView",
            "HorizontalHeaderViewDelegate",
            "Label",
            "Page",
            "Pane",
            "ScrollBar",
            "ScrollIndicator",
            "ScrollView",
            "SelectionRectangle",
            "SplitView",
            "StackView",
            "SwipeView",
            "TreeViewDelegate",
            "Tumbler",
            "VerticalHeaderView",
            "VerticalHeaderViewDelegate",
        ],
    ),
];

/// Qt's styles there is no qmldir of where Qt runs on Linux: of what they
/// leave to their fallback, what no style writes is known, and for the rest
/// Ljós's own table is asked.
const STYLES_ELSEWHERE: &[&str] = &[
    "QtQuick.Controls.Windows",
    "QtQuick.Controls.iOS",
    "QtQuick.Controls.macOS",
];

/// What Ljós's own table lists in `QtQml` and Qt has in the builtins and
/// the modules `QtQml` imports.
const QML_BRINGS: &[&str] = &[
    "Component",
    "Qt",
    "QtObject",
    "WorkerScript",
    "bool",
    "int",
    "point",
    "real",
    "rect",
    "size",
    "string",
    "url",
    "var",
];

impl Module {
    /// Whether this module has the type `name` only through a module that
    /// comes with it: `QtQuick` has `Timer` from `QtQml`, and
    /// `QtQuick.Controls` every control from its style. Of a name it does
    /// not have at all, this says nothing.
    ///
    /// The answer is Qt's with either table: Ljós's own files some types
    /// under another module than Qt does.
    ///
    /// Every type of a module of Ljós's own is that module's, whatever it
    /// is built from.
    pub fn only_brings(&self, name: &str) -> bool {
        let uri = self.uri;
        if uri == "Ljos" || uri.starts_with("Ljos.") {
            return false;
        }
        if uri == "QtQuick.Controls" {
            return true;
        }
        if let Some((_, brought)) = STYLES.iter().find(|(style, _)| *style == uri) {
            return NO_STYLE_WRITES.contains(&name) || brought.contains(&name);
        }
        let listed_elsewhere = match uri {
            "QtQml" => QML_BRINGS.contains(&name),
            "QtQuick" => name == "Easing",
            _ if STYLES_ELSEWHERE.contains(&uri) => NO_STYLE_WRITES.contains(&name),
            _ => false,
        };
        listed_elsewhere || !self.exports.contains_key(name)
    }
}
