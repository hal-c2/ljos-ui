// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-horizontalheaderview.html and
// Material 3's https://m3.material.io/components/data-tables (a header
// cell): the surface container filled, its label medium text in
// onSurfaceVariant (the accent while selected), a divider line along the
// edge facing the table and the edge facing the next section.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

// The section's role named by the header's textRole, centred.
T.HeaderViewDelegate {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 12
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: selected

    background: Component {
        Rectangle {
            readonly property bool dark: control.Material.theme === Material.Dark
            implicitHeight: 56
            color: M3.surfaceContainer(dark)

            // Dividers: below the cell, and between it and the next one.
            Rectangle {
                width: parent.width
                height: 1
                y: parent.height - 1
                color: control.Material.dividerColor
            }
            Rectangle {
                width: 1
                height: parent.height
                x: parent.width - 1
                color: control.Material.dividerColor
            }
        }
    }

    contentItem: Component {
        Text {
            readonly property bool dark: control.Material.theme === Material.Dark
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            font.family: control.font.family
            font.pixelSize: 14
            font.weight: Font.Medium
            color: control.highlighted ? control.Material.accent : M3.onSurfaceVariant(dark)
            text: control.model[control.headerView.textRole] ?? ""
        }
    }
}
