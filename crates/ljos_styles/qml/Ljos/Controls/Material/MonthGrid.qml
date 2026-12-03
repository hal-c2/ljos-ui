// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/MonthGrid.qml; m3.material.io/
// components/date-pickers/specs: day cells are 40 circles, body large;
// today has a 1 px primary outline and primary text; days of the months
// beside it are onSurfaceVariant at 0.38; hover .08 and press .10 state
// layers. The grid has no selection of its own (DECISION: the API has no
// selected day, so the primary fill is not drawn; an app that selects draws
// its own delegate).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0
    font.pixelSize: MaterialTheme.bodyLarge

    delegate: Component {
        Item {
            id: cell
            required property var model

            readonly property bool inMonth: model.month === control.month
            readonly property real size: Math.min(40, Math.min(width, height))

            HoverHandler { id: hover }
            TapHandler { id: tap }

            Rectangle {
                id: disc
                anchors.centerIn: parent
                width: cell.size
                height: cell.size
                radius: width / 2
                color: "transparent"
                border.width: cell.model.today ? 1 : 0
                border.color: MaterialTheme.primary

                StateLayer {
                    anchors.fill: parent
                    radius: parent.radius
                    ink: MaterialTheme.onSurface
                    hovered: hover.hovered
                    pressed: tap.pressed
                }
                Ripple {
                    anchors.fill: parent
                    clipRadius: parent.radius
                    ink: MaterialTheme.onSurface
                    pressed: tap.pressed
                    pressX: tap.point.position.x - (cell.width - cell.size) / 2
                    pressY: tap.point.position.y - (cell.height - cell.size) / 2
                }
            }
            Text {
                anchors.centerIn: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.model.day
                font.pixelSize: MaterialTheme.bodyLarge
                color: cell.model.today ? MaterialTheme.primary : MaterialTheme.onSurface
                opacity: cell.inMonth ? 1 : MaterialTheme.disabledContentOpacity
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
