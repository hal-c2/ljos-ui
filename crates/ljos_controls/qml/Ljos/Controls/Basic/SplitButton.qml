// Ljos.Controls.Basic's split button (docs/DIALECT.md §4.16): the same
// action and menu as Ljos.Controls' (its file says how they behave), as
// two of the Basic style's buttons side by side.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Basic as Basic

T.Control {
    id: control

    property string text: ""
    property string iconName: ""
    property bool compact: false
    property bool actionEnabled: true
    property bool menuEnabled: true
    property T.Popup menu: null
    property string menuName: text.length > 0 ? qsTr("More %1 options").arg(text)
                                              : qsTr("More options")

    signal clicked()
    signal menuRequested()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 1

    // `chevron` is the button that opens it, whose far edge from the
    // start the menu is set against.
    function openMenu(chevron: Item) {
        if (menu)
            opened.show(menu, chevron)
        control.menuRequested()
    }

    // The menu opened last: under the chevron's end, and kept there as the
    // button's width changes. The row of the two is set against the start,
    // so a wider button leaves the chevron short of its end.
    QtObject {
        id: opened
        property T.Popup menu: null
        property Item chevron: null
        readonly property real start: chevron ? control.contentItem.x + chevron.x : 0
        readonly property real end: chevron ? start + chevron.width : control.width

        // `popup` is the one that opens here, so a menu given later does not
        // move this one or leave it bound to nothing.
        function show(popup: T.Popup, button: Item) {
            popup.parent = control
            // A popover places itself by its edge.
            if (popup.side === undefined) {
                opened.chevron = button
                opened.menu = popup
            }
            popup.open()
        }
    }
    Binding {
        target: opened.menu
        property: "x"
        value: !opened.menu ? 0 : control.mirrored ? opened.start : opened.end - opened.menu.width
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: opened.menu
        property: "y"
        value: control.height
        restoreMode: Binding.RestoreNone
    }

    contentItem: Component {
        Row {
            spacing: control.spacing
            layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
            // The direction is the control's own mirroring already: the row
            // mirrored again by what the control passes on would undo it.
            LayoutMirroring.enabled: false

            // The Basic style has no icons of its own; `iconName` is kept
            // so a file moves between the modules by its import alone, and
            // a compact one still shows its text.
            Basic.Button {
                objectName: "action"
                text: control.text
                font: control.font
                enabled: control.actionEnabled
                Accessible.name: control.text
                onClicked: control.clicked()
            }

            Basic.Button {
                id: more
                objectName: "more"
                text: "▾"
                font: control.font
                enabled: control.menuEnabled
                Accessible.name: control.menuName
                onClicked: control.openMenu(more)
            }
        }
    }
}
