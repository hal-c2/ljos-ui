// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// EmptyState drawn after Apple's Human Interface Guidelines, "Loading"
// and "Empty states" (developer.apple.com/design/human-interface-guidelines/loading):
// the look of a content-unavailable view: centred, a 48-point icon in
// secondaryLabel, a bold 22-point title, a 15-point description in
// secondaryLabel, and at most two actions, a tinted button and a plain one.
// `status` is "empty", "loading" (a ring of spokes, which pulses with
// reduced motion) or "error" (a warning icon in systemRed).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls as L

T.Control {
    id: control

    property string status: "empty"
    property string iconName: "inbox"
    property string title: ""
    property string description: ""
    property string actionText: ""
    property string secondaryActionText: ""
    // Text wider than this wraps; a description keeps to two lines.
    property real maximumTextWidth: 360

    signal actionTriggered()
    signal secondaryActionTriggered()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Placed by its top, so the icon and title stay put as the actions
    // come and go; the view it fills gives the room around it.
    padding: 0
    spacing: IOSTheme.spacing

    // The text keeps to the width the control is given, and wraps or
    // elides in it; what the control asks for is still the width its text
    // would take up to `maximumTextWidth`, whatever width it is given, so
    // a layout that gives it less does not make it ask for less.
    contentItem: Component {
        Item {
            implicitWidth: Math.max(mark.width,
                                    title.text.length > 0 ? Math.min(title.implicitWidth, control.maximumTextWidth) : 0,
                                    description.text.length > 0 ? Math.min(description.implicitWidth, control.maximumTextWidth) : 0,
                                    control.actionText.length > 0 || control.secondaryActionText.length > 0 ? actionsBox.width : 0)
            implicitHeight: column.implicitHeight

            // Each part is centred in an item as wide as the column, where
            // its anchor holds: a column places what it holds along it only,
            // and an anchor rounds the centre as an alignment across it would
            // not (docs/DIALECT.md §4.6).
            Column {
                id: column
                width: parent.width
                spacing: control.spacing

                Item {
                    width: column.width
                    height: mark.height
                    Item {
                        id: mark
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 48
                        height: 48 + IOSTheme.spacingSmall

                        L.Icon {
                            id: glyph
                            objectName: "glyph"
                            visible: control.status !== "loading"
                            anchors.horizontalCenter: parent.horizontalCenter
                            name: control.status === "error" ? "circle-alert" : control.iconName
                            size: 48
                            color: control.status === "error" ? IOSTheme.systemRed : IOSTheme.secondaryLabel
                        }
                        // Loading is the system's activity indicator, still
                        // while it is not shown.
                        ActivitySpokes {
                            objectName: "spokes"
                            visible: control.status === "loading"
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 37
                            height: 37
                            color: IOSTheme.systemGray
                            running: visible && control.visible
                        }
                    }
                }

                Item {
                    width: column.width
                    height: title.height
                    visible: title.text.length > 0
                    Text {
                        id: title
                        objectName: "title"
                        visible: text.length > 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(implicitWidth, control.maximumTextWidth, column.width)
                        text: control.title
                        color: IOSTheme.label
                        font.pixelSize: IOSTheme.title2Size
                        font.weight: Font.Bold
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        Accessible.role: Accessible.Heading
                    }
                }

                Item {
                    width: column.width
                    height: description.height
                    visible: description.text.length > 0
                    Text {
                        id: description
                        objectName: "description"
                        visible: text.length > 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(implicitWidth, control.maximumTextWidth, column.width)
                        text: control.description
                        color: IOSTheme.secondaryLabel
                        font.family: control.font.family
                        font.pixelSize: IOSTheme.fontSizeSmall
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                }

                Item {
                    width: column.width
                    height: actionsBox.height
                    visible: control.actionText.length > 0 || control.secondaryActionText.length > 0
                    Item {
                        id: actionsBox
                        visible: actions.visible
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: actions.width
                        height: actions.height + IOSTheme.spacingSmall

                        Row {
                            id: actions
                            y: IOSTheme.spacingSmall
                            visible: control.actionText.length > 0 || control.secondaryActionText.length > 0
                            spacing: IOSTheme.spacing
                            layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                            // The direction is the control's own mirroring already: the row
                            // mirrored again by what the control passes on would undo it.
                            LayoutMirroring.enabled: false

                            // A plain tint button.
                            Button {
                                objectName: "secondaryAction"
                                visible: control.secondaryActionText.length > 0
                                subtle: true
                                text: control.secondaryActionText
                                onClicked: control.secondaryActionTriggered()
                            }

                            // A tinted iOS button.
                            Button {
                                objectName: "action"
                                visible: control.actionText.length > 0
                                text: control.actionText
                                onClicked: control.actionTriggered()
                            }
                        }
                    }
                }
            }
        }
    }
}
