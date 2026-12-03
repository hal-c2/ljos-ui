// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-pageindicator.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// public guidance on carousels and pagers (https://m3.material.io/components).
//
// A dot of 8 per page, 8 apart: the current one in the accent at full
// strength, the others in it at 38 %, a pressed one between at 60 %. The dots
// only change colour, so Motion.reduced changes nothing.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.PageIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    spacing: 8

    delegate: Component {
        Rectangle {
            required property int index

            implicitWidth: 8
            implicitHeight: 8
            radius: width / 2
            color: control.Material.accent
            opacity: index === control.currentIndex ? 1.0 : pressed ? 0.6 : M3.disabledContentOpacity

            Behavior on opacity { NumberAnimation { duration: M3.short2 } }
        }
    }

    // The template puts the dots in it.
    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }
}
