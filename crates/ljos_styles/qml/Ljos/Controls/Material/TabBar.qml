// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/TabBar.qml, drawn as M3's primary tabs. Sources:
// m3.material.io/components/tabs/specs (surface, a 1 px outlineVariant
// divider, a 3 px primary active indicator with rounded top corners as wide
// as the tab's content), styles/motion/easing-and-duration (the indicator
// moves in medium2, emphasized).
//
// DECISION: the TabBar draws one indicator, in its background, from its
// current tab's geometry (TabButton.qml's content says how wide its label
// or icon is, `markWidth`), and moves it with a Behavior; with reduced
// motion it is at the tab at once. Tabs draw no indicator of their own.
import QtQuick
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Tabs that do not fit end at the strip's edge rather than drawing over
    // what is beside it.
    clip: true
    spacing: 0
    padding: 0

    // A row of the tabs that scrolls when they do not fit, and keeps the
    // current one in view.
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
            preferredHighlightBegin: 40
            preferredHighlightEnd: width - 40
        }
    }

    background: Component {
        Rectangle {
            id: bg
            // Taller when the current tab stacks an icon over its text.
            implicitHeight: MaterialTheme.tabHeight
                            + (control.currentItem && control.currentItem.contentItem
                               && control.currentItem.contentItem.iconOverText === true ? 16 : 0)
            color: MaterialTheme.surface

            Rectangle {
                objectName: "divider"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: MaterialTheme.outlineVariant
            }

            // The active indicator: as wide as the current tab's label or
            // icon (at least 24), centred in the tab, 3 px high on the foot.
            Rectangle {
                id: indicator
                objectName: "indicator"
                readonly property Item tab: control.currentItem
                readonly property real mark: tab && tab.contentItem && tab.contentItem.markWidth !== undefined
                                             ? tab.contentItem.markWidth : (tab ? tab.width : 0)
                readonly property real markW: Math.max(24, mark)
                readonly property real scrolled: control.contentItem && control.contentItem.contentX !== undefined
                                                 ? control.contentItem.contentX : 0
                visible: tab !== null && control.count > 0
                width: markW
                height: 3
                x: tab ? control.leftPadding + tab.x - scrolled + (tab.width - markW) / 2 : 0
                y: parent.height - height
                topLeftRadius: 3
                topRightRadius: 3
                color: MaterialTheme.primary

                // Not while the strip scrolls under it: it follows its tab.
                Behavior on x {
                    enabled: !Motion.reduced && !(control.contentItem && control.contentItem.moving)
                    NumberAnimation { duration: M3.medium2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate }
                }
                Behavior on width {
                    enabled: !Motion.reduced
                    NumberAnimation { duration: M3.medium2; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate }
                }
            }
        }
    }
}
