// Ljos.Controls.macOS (docs/DIALECT.md §4.16): what a view shows where it
// has nothing to show yet, the macOS way: a large icon in the tertiary
// label colour (no tile), a title 13 points semibold, a line or two of
// secondary text that says why, and at most two push buttons, the main one
// the default button. `status` is "empty", "loading" (the system's
// spinner, which pulses with reduced motion) or "error" (the icon is a
// warning). The same API as Ljos.Controls' EmptyState. CLEAN_ROOM.md:
// written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html, Apple's
// Human Interface Guidelines ("Progress indicators", "Color",
// "Typography", "Buttons") and QtQuick/Controls/macOS/impl/README.md.
//
// DECISION: the actions are in the order the brief gives, the main one
// first.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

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
    spacing: MacOSTheme.spacing

    // The text keeps to the width the control is given, and wraps or
    // elides in it; what the control asks for is still the width its text
    // would take up to `maximumTextWidth`, whatever width it is given, so
    // a layout that gives it less does not make it ask for less.
    contentItem: Component {
        Item {
            implicitWidth: Math.max(tile.width,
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
                    height: tile.height
                    Item {
                        id: tile
                        objectName: "tile"
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 48
                        height: 48 + MacOSTheme.spacingSmall

                        Icon {
                            id: glyph
                            objectName: "glyph"
                            x: (parent.width - width) / 2
                            y: (48 - height) / 2
                            visible: control.status !== "loading"
                            name: control.status === "error" ? "circle-alert" : control.iconName
                            size: 40
                            color: control.status === "error" ? MacOSTheme.warning : MacOSTheme.tertiaryLabel
                        }

                        // The spinner pulses by itself under reduced motion.
                        Spinner {
                            id: spinner
                            objectName: "spinner"
                            x: (parent.width - width) / 2
                            y: (48 - height) / 2
                            look: MacOSTheme
                            size: MacOSTheme.metrics.spinner
                            visible: control.status === "loading"
                            running: control.status === "loading" && control.visible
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
                        color: MacOSTheme.label
                        font.family: control.font.family
                        font.pixelSize: MacOSTheme.fontSize
                        font.weight: Font.DemiBold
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
                        color: MacOSTheme.secondaryLabel
                        font.family: control.font.family
                        font.pixelSize: MacOSTheme.fontSize - 1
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
                        height: actions.height + MacOSTheme.spacingSmall

                        Row {
                            id: actions
                            y: MacOSTheme.spacingSmall
                            visible: control.actionText.length > 0 || control.secondaryActionText.length > 0
                            spacing: MacOSTheme.spacing
                            layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                            // The direction is the control's own mirroring already: the row
                            // mirrored again by what the control passes on would undo it.
                            LayoutMirroring.enabled: false

                            Button {
                                objectName: "action"
                                visible: control.actionText.length > 0
                                primary: true
                                text: control.actionText
                                onClicked: control.actionTriggered()
                            }

                            Button {
                                objectName: "secondaryAction"
                                visible: control.secondaryActionText.length > 0
                                text: control.secondaryActionText
                                onClicked: control.secondaryActionTriggered()
                            }
                        }
                    }
                }
            }
        }
    }
}
