// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A cell's display text, plain, with hairline separators; a selected or
// current cell is the tint at 15 %.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TableViewDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 8
    verticalPadding: 0
    spacing: 0
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: host.selected || host.current

    background: Component {
        Rectangle {
            implicitHeight: IOSStyle.rowHeight
            color: host.highlighted ? IOSStyle.alpha(host.palette.accent, 0.15)
                                    : IOSStyle.secondarySystemGroupedBackground
            Behavior on color { ColorAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
            Rectangle {
                y: parent.height - height
                width: parent.width
                height: IOSStyle.separatorWidth / 2
                color: IOSStyle.separator
            }
            Rectangle {
                x: parent.width - width
                width: IOSStyle.separatorWidth / 2
                height: parent.height
                color: IOSStyle.separator
            }
        }
    }

    contentItem: Component {
        Text {
            text: model.display ?? ""
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: host.palette.windowText
        }
    }
}
