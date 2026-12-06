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

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 12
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

    // TabBar falls back to Fusion, so the tab brings its own strip: a well
    // behind one segment, which is raised when it is the current tab.
    background: Component {
        Item {
            implicitWidth: 64
            implicitHeight: control.metrics.segmentHeight
            opacity: control.enabled ? 1 : 0.5

            Rectangle {
                width: parent.width
                height: parent.height
                color: control.look.glass ? Aqua.glassWell(control.look.dark) : control.look.well
            }

            Segment {
                width: parent.width
                height: parent.height
                look: control.look
                selected: control.checked
                down: control.down
                focusShown: control.visualFocus
                mirrored: control.mirrored
                radius: Aqua.boxRadius
            }
        }
    }
}
