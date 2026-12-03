// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables": section headers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A section header: 13pt secondaryLabel text on systemGroupedBackground
// with a hairline. DECISION: no uppercase transform (the app writes its text).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.HeaderViewDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 8
    verticalPadding: 6
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: selected

    background: Component {
        Rectangle {
            implicitHeight: 32
            color: IOSStyle.systemGroupedBackground
            Rectangle {
                y: parent.height - height
                width: parent.width
                height: IOSStyle.separatorWidth / 2
                color: IOSStyle.separator
            }
        }
    }

    contentItem: Component {
        Text {
            text: host.model[host.headerView.textRole] ?? ""
            font.family: host.font.family
            font.pixelSize: IOSStyle.footnoteSize
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            color: host.highlighted ? host.palette.accent : IOSStyle.secondaryLabel
        }
    }
}
