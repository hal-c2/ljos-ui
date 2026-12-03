// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-page.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// surface role (https://m3.material.io/styles/color/roles).
// The page is the theme's background colour; the header and the footer are
// the template's, set above and below the content.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.Page {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    background: Component {
        Rectangle {
            color: control.Material.backgroundColor
        }
    }
}
