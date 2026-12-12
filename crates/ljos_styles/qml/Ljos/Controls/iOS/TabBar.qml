// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' TabBar drawn after Apple's Human Interface Guidelines, "Segmented controls" (developer.apple.com/design/human-interface-guidelines/segmented-controls).
//
// A UISegmentedControl: a 32-point track on the tertiary fill, its tabs of
// equal width, and the current one a raised pill that springs to it (it
// moves without the spring with reduced motion). Tabs too many to fit
// scroll, and the current one is kept in view.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass
import Ljos.Controls.iOS.impl

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // DECISION: under glass the row clips its tabs and the bar does not,
    // so the glass's shadow is not cut at the bar's edge.
    clip: !control.IOSLook.scheme.glass
    spacing: 0
    // The pill's inset from the track.
    padding: control.IOSLook.scheme.spacingSmall / 2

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
            preferredHighlightBegin: control.IOSLook.scheme.minimumTarget
            preferredHighlightEnd: width - control.IOSLook.scheme.minimumTarget
            clip: control.IOSLook.scheme.glass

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
                    enabled: !control.IOSLook.scheme.reducedMotion && pill.visible
                    SpringAnimation {
                        spring: control.IOSLook.scheme.spring
                        damping: control.IOSLook.scheme.damping
                        epsilon: 0.25
                    }
                }
                Behavior on width {
                    enabled: !control.IOSLook.scheme.reducedMotion && pill.visible
                    NumberAnimation { duration: control.IOSLook.scheme.settle; easing.type: Easing.OutCubic }
                }

                // On glass: a capsule of plain fill, no shadow, since glass
                // is never laid on glass (docs/research/liquid-glass.md §6).
                SoftShadow {
                    visible: !control.IOSLook.scheme.glass
                    width: parent.width
                    height: parent.height
                    radius: control.IOSLook.scheme.segmentRadius - control.padding
                    offset: 1
                    spread: 2
                    color: control.IOSLook.scheme.shadow
                }
                Rectangle {
                    width: parent.width
                    height: parent.height
                    radius: control.IOSLook.scheme.glass ? height / 2 : control.IOSLook.scheme.segmentRadius - control.padding
                    color: control.IOSLook.scheme.glass ? control.IOSLook.scheme.tertiarySystemFill : control.IOSLook.scheme.selectedSegment
                }
            }
        }
    }

    background: Component {
        Item {
            implicitHeight: control.IOSLook.scheme.segmentHeight

            Rectangle {
                objectName: "track"
                width: parent.width
                height: parent.height
                radius: control.IOSLook.scheme.segmentRadius
                color: control.IOSLook.scheme.tertiarySystemFill
                visible: !control.IOSLook.scheme.glass
            }
            // Liquid Glass (iOS 26; docs/research/liquid-glass.md §6): the bar is
            // a capsule of glass floating over the content, the current tab a
            // capsule of plain fill on it. DECISION: the style gives the shape and
            // the material; where the bar floats (inset from the bottom edge) is
            // the app's layout, as any control's place is.
            Glass {
                objectName: "glass"
                width: parent.width
                height: parent.height
                visible: control.IOSLook.scheme.glass
                size: LiquidGlass.medium
                schemeDark: control.IOSLook.scheme.dark
                highContrast: control.IOSLook.scheme.highContrast
                borders: IOSStyle.glassBorders
                reducedMotion: control.IOSLook.scheme.reducedMotion
                glassLook: control.IOSLook.scheme.glassLook
                radius: height / 2
            }
        }
    }
}
