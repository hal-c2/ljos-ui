// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Segmented controls"; "Tab views"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.TabButton {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    // Its own width, so the bar does not share its width out among the
    // tabs: a tab is as wide as what it says. With Liquid Glass on, every
    // segment of a bar is as wide as its widest (TabBar.qml).
    width: look.glass && T.TabBar.tabBar && T.TabBar.tabBar.segmentWidth !== undefined
           ? T.TabBar.tabBar.segmentWidth : implicitWidth
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // With Liquid Glass on, a glass button's padding beside the text: 12
    // at the regular size, as Apple's segments measure ("Three", 35 wide,
    // in a 59-point segment); flat, as `Ljos.Controls.macOS`' tab pads.
    horizontalPadding: look.glass ? metrics.buttonPadding : Aqua.spacing + 2
    verticalPadding: 2
    spacing: 6

    icon.width: metrics.iconSize
    icon.height: metrics.iconSize

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            // The accent-filled selection of Liquid Glass (impl/Segment.qml)
            // takes the text on the accent.
            color: !control.enabled ? control.look.disabledControlText
                 : control.look.glass && control.checked && !control.down ? control.look.accentText
                 : control.look.label
        }
    }

    // In a TabBar the bar draws the strip and a tab its segment on it,
    // with a hairline to the next unless one of them is current; a tab on
    // its own brings its own strip.
    background: Component {
        Item {
            readonly property bool accentFilled: segment.accentFilled
            implicitWidth: control.metrics.segmentHeight
            implicitHeight: control.metrics.segmentHeight
            opacity: control.enabled ? 1 : 0.5

            Rectangle {
                visible: !control.T.TabBar.tabBar
                width: parent.width
                height: parent.height
                radius: Aqua.boxRadius
                color: control.look.glass ? Aqua.glassWell(control.look.dark) : control.look.well
            }

            Segment {
                id: segment
                width: parent.width
                height: parent.height
                look: control.look
                selected: control.checked
                down: control.down
                pressX: control.pressX
                pressY: control.pressY
                focusShown: control.visualFocus
                mirrored: control.mirrored
                radius: Aqua.boxRadius
                separatorAfter: control.T.TabBar.tabBar
                                ? control.T.TabBar.index !== control.T.TabBar.tabBar.count - 1 : false
            }
        }
    }
}
