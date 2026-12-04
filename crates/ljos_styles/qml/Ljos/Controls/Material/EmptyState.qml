// Ljós's dialect in Material 3 (docs/research/native-styles.md): what a view
// shows where it has nothing to show. Sources: m3.material.io/styles/
// typography/type-scale-tokens (title large, body medium), styles/icons
// (a 48 px icon), components/buttons/specs; the API (status, iconName,
// title, description, actionText, secondaryActionText, maximumTextWidth,
// actionTriggered, secondaryActionTriggered) is crates/ljos_controls/qml/
// Ljos/Controls/EmptyState.qml's. Drawn as an icon on surface variant, a
// title on surface, a body on surface variant and this style's Buttons (the
// main action filled, the other a text button).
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

    padding: 0
    spacing: MaterialTheme.spacing
    font.pixelSize: MaterialTheme.bodyMedium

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

                // M3 has no tile round an empty state's icon: the 48 px
                // icon stands on the surface (objectName kept as "tile").
                Item {
                    width: column.width
                    height: tileBox.height
                    Item {
                        id: tileBox
                        objectName: "tile"
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 48
                        height: 48 + MaterialTheme.spacingSmall

                        Icon {
                            id: glyph
                            objectName: "glyph"
                            x: (parent.width - width) / 2
                            y: 0
                            name: control.status === "loading" ? "circle-dashed"
                                  : control.status === "error" ? "circle-alert" : control.iconName
                            size: 48
                            color: control.status === "error" ? MaterialTheme.error : MaterialTheme.onSurfaceVariant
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
                        color: MaterialTheme.onSurface
                        font.pixelSize: MaterialTheme.titleLarge
                        font.weight: MaterialTheme.weightRegular
                        lineHeight: 28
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
                        color: MaterialTheme.onSurfaceVariant
                        font: control.font
                        lineHeight: 20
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
                        height: actions.height + MaterialTheme.spacingSmall

                        Row {
                            id: actions
                            y: MaterialTheme.spacingSmall
                            visible: control.actionText.length > 0 || control.secondaryActionText.length > 0
                            spacing: MaterialTheme.spacing
                            layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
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
