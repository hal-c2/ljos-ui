// Ljos.Controls.Windows (docs/research/native-styles.md): EmptyState with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the same layout, in a square 1px tile, with Windows' text sizes and colours and this module's Buttons. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T
import Ljos.Design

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

    // Placed by its top, so the tile and title stay put as the actions
    // come and go; the view it fills gives the room around it.
    padding: 0
    spacing: WindowsTheme.spacing

    // The text keeps to the width the control is given, and wraps or
    // elides in it; what the control asks for is still the width its text
    // would take up to `maximumTextWidth`, whatever width it is given, so
    // a layout that gives it less does not make it ask for less.
    contentItem: Component {
        Item {
            implicitWidth: Math.max(tileBox.width,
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
                    height: tileBox.height
                    Item {
                        id: tileBox
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: tile.width
                        height: tile.height + WindowsTheme.spacingSmall

                        Rectangle {
                            id: tile
                            objectName: "tile"
                            width: 40
                            height: 40
                            radius: WindowsTheme.radius
                            // A well in the page rather than a raised part, so the
                            // tile reads as a mark, not as something to press.
                            color: WindowsTheme.window
                            border.width: 1
                            border.color: WindowsTheme.separator

                            Icon {
                                id: glyph
                                objectName: "glyph"
                                anchors.centerIn: parent
                                name: control.status === "loading" ? "circle-dashed"
                                      : control.status === "error" ? "circle-alert" : control.iconName
                                size: WindowsTheme.iconSize + 8
                                color: control.status === "error" ? WindowsTheme.danger : WindowsTheme.glyph
                                // Loading turns it; with reduced motion it pulses
                                // instead, so the wait still shows.
                                rotation: 0
                                opacity: 1

                                RotationAnimation on rotation {
                                    running: control.status === "loading" && control.visible && !Motion.reduced
                                    from: 0
                                    to: 360
                                    duration: 1600
                                    loops: Animation.Infinite
                                    // A stopped animation leaves the angle where it
                                    // was, so the icon that follows would be tilted.
                                    onRunningChanged: if (!running) glyph.rotation = 0
                                }
                                SequentialAnimation on opacity {
                                    running: control.status === "loading" && control.visible && Motion.reduced
                                    loops: Animation.Infinite
                                    onRunningChanged: if (!running) glyph.opacity = 1
                                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                                }
                            }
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
                        color: WindowsTheme.windowText
                        font.pixelSize: WindowsTheme.fontSizeHeading
                        font.weight: Font.DemiBold
                        lineHeight: 22
                        lineHeightMode: Text.FixedHeight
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
                        color: WindowsTheme.textMuted
                        font: control.font
                        lineHeight: 18
                        lineHeightMode: Text.FixedHeight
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
                        height: actions.height + WindowsTheme.spacingSmall

                        Row {
                            id: actions
                            y: WindowsTheme.spacingSmall
                            visible: control.actionText.length > 0 || control.secondaryActionText.length > 0
                            spacing: WindowsTheme.spacing
                            layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                            // The direction is the control's own mirroring already: the row
                            // mirrored again by what the control passes on would undo it.
                            LayoutMirroring.enabled: false

                            Button {
                                objectName: "secondaryAction"
                                visible: control.secondaryActionText.length > 0
                                text: control.secondaryActionText
                                onClicked: control.secondaryActionTriggered()
                            }

                            Button {
                                objectName: "action"
                                visible: control.actionText.length > 0
                                primary: true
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
