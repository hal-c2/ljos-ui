// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Segmented controls" (developer.apple.com/design/human-interface-guidelines/segmented-controls),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// UISegmentedControl: a 32-point track whose current segment is a
// raised pill that springs to the current button.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TabBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 0

    contentItem: Component {
        ListView {
            model: host.contentModel
            currentIndex: host.currentIndex

            spacing: host.spacing
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.AutoFlickIfNeeded
            snapMode: ListView.SnapToItem

            highlightMoveDuration: 0
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: 40
            preferredHighlightEnd: width - 40
        }
    }

    // The track, and the pill under the labels. The buttons draw the
    // hairlines between themselves.
    background: Component {
        Item {
            implicitWidth: 200
            implicitHeight: IOSStyle.segmentHeight

            Rectangle {
                anchors.fill: parent
                radius: IOSStyle.segmentRadius
                color: IOSStyle.tertiarySystemFill
            }
            SegmentPill {
                target: host.currentItem
                offsetX: host.leftPadding - host.leftInset
                offsetY: host.topPadding - host.topInset
            }
        }
    }
}
