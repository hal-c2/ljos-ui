// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' TabBar drawn after Apple's Human Interface Guidelines, "Segmented controls" (developer.apple.com/design/human-interface-guidelines/segmented-controls).
//
// A UISegmentedControl: a 32-point track on the tertiary fill, its tabs of
// equal width, and the current one a raised pill that springs to it (it
// moves without the spring with reduced motion). Tabs too many to fit
// scroll, and the current one is kept in view.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    clip: true
    spacing: 0
    // The pill's inset from the track.
    padding: IOSTheme.spacingSmall / 2

    // A row of the tabs that scrolls when they do not fit, and keeps the
    // current one in view. The pill is its first child, under the tabs.
    contentItem: Component {
        ListView {
            model: control.contentModel
            currentIndex: control.currentIndex

            spacing: control.spacing
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.AutoFlickIfNeeded
            snapMode: ListView.SnapToItem

            highlightMoveDuration: 0
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: IOSTheme.minimumTarget
            preferredHighlightEnd: width - IOSTheme.minimumTarget

            Item {
                id: pill
                objectName: "pill"
                // `count` is read so the pill finds its tab once they exist.
                readonly property Item target: control.count > 0 && control.currentIndex >= 0
                                               ? control.itemAt(control.currentIndex) : null
                z: -1
                visible: target !== null
                x: target ? target.x : 0
                y: target ? target.y : 0
                width: target ? target.width : 0
                height: target ? target.height : 0

                // DECISION: a spring where the pill settles, none with
                // reduced motion; the tabs' weight still changes.
                Behavior on x {
                    enabled: !IOSTheme.reducedMotion && pill.visible
                    SpringAnimation {
                        spring: IOSTheme.spring
                        damping: IOSTheme.damping
                        epsilon: 0.25
                    }
                }
                Behavior on width {
                    enabled: !IOSTheme.reducedMotion && pill.visible
                    NumberAnimation { duration: IOSTheme.settle; easing.type: Easing.OutCubic }
                }

                SoftShadow {
                    width: parent.width
                    height: parent.height
                    radius: IOSTheme.segmentRadius - control.padding
                    offset: 1
                    spread: 2
                    color: IOSTheme.shadow
                }
                Rectangle {
                    width: parent.width
                    height: parent.height
                    radius: IOSTheme.segmentRadius - control.padding
                    color: IOSTheme.selectedSegment
                }
            }
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: IOSTheme.segmentHeight
            radius: IOSTheme.segmentRadius
            color: IOSTheme.tertiarySystemFill
        }
    }
}
