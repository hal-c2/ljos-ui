// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Help tags", "Motion").
//
// A tooltip is a small rounded plate in the tooltip colours with a
// hairline edge, its text 11 points, 4 above and below it and 6 at the
// sides. It fades in and out.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

T.ToolTip {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: 6
    verticalPadding: 4
    font.pixelSize: Aqua.fontSizeSmall

    enter: PopupFade {}
    exit: PopupFadeOut {}

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: control.look.toolTipText
        }
    }

    background: Component {
        Rectangle {
            radius: Aqua.toolTipRadius
            color: control.look.glass ? "transparent" : control.look.toolTipBackground
            border.width: control.look.glass ? 0 : 0.5
            border.color: control.look.separator

            // Liquid Glass (macOS 26; docs/research/liquid-glass.md §5).
            // DECISION: a tooltip is the medium tier, a popover's: it
            // floats over content as one does.
            Glass {
                width: parent.width
                height: parent.height
                visible: control.look.glass
                size: LiquidGlass.medium
                // Apple's macOS glass keeps the window's appearance.
                adaptsToContent: false
                schemeDark: control.look.dark
                highContrast: control.look.glassContrast
                borders: control.look.glassBorders
                reducedMotion: Aqua.reducedMotion
                glassLook: control.look.glassLook
                radius: parent.radius
            }
        }
    }
}
