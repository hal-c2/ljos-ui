// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-scrollindicator.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// public guidance on scrolling surfaces (https://m3.material.io/foundations).
//
// The ScrollBar's handle without the hover or the press: 4 px, full radius,
// onSurfaceVariant at 38 %, shown while the content moves and faded out a
// while after (the fade stays under Motion.reduced; nothing moves or grows).
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.ScrollIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark

    padding: 2

    contentItem: Component {
        Rectangle {
            id: handle

            readonly property bool shown: control.active && control.size < 1.0

            implicitWidth: 4
            implicitHeight: 4
            radius: Math.min(width, height) / 2
            color: M3.alpha(M3.onSurfaceVariant(control.__dark), 0.38)
            opacity: 0.0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1.0
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1.0

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 450 }
                NumberAnimation { target: handle; property: "opacity"; to: 0.0; duration: 200 }
            }
        }
    }
}
