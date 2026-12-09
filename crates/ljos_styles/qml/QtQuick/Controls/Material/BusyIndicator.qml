// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-busyindicator.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// circular progress indicator specs
// (https://m3.material.io/components/progress-indicators/specs).
//
// A 48 ring, stroke 4, an arc of the accent a little under three quarters
// round it turning while the indicator runs. It fades out when it stops,
// and a stopped one turns nothing.
// The ring is impl/BusyIndicatorImpl.qml, which says what it does under
// reduced motion.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        BusyIndicatorImpl {
            implicitWidth: 48
            implicitHeight: 48
            color: control.Material.accent
            // It keeps turning while it fades out.
            running: control.running || opacity > 0
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: 250 }
            }
        }
    }
}
