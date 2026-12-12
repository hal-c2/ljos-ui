// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a short note, 11 points on
// the tooltip colour with a separator edge, rounded 4, no arrow, fading in
// and out; the same API as Ljos.Controls' ToolTip. CLEAN_ROOM.md: written
// from https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Help tags") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl
import Ljos.Controls.LiquidGlass

T.ToolTip {
    id: control

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: control.MacOSLook.scheme.spacingSmall
    horizontalPadding: 6
    font.pixelSize: control.MacOSLook.scheme.fontSizeSmall

    enter: PopupEnter {}
    exit: PopupExit {}

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: control.MacOSLook.scheme.toolTipText
        }
    }

    background: Component {
        Rectangle {
            radius: Aqua.toolTipRadius
            color: control.MacOSLook.scheme.glass ? "transparent" : control.MacOSLook.scheme.toolTipBackground
            border.width: control.MacOSLook.scheme.glass ? 0 : 0.5
            border.color: control.MacOSLook.scheme.separator

            // Liquid Glass (macOS 26; docs/research/liquid-glass.md §5).
            // DECISION: a tooltip is the medium tier, a popover's: it
            // floats over content as one does.
            Glass {
                anchors.fill: parent
                visible: control.MacOSLook.scheme.glass
                size: LiquidGlass.medium
                // Apple's macOS glass keeps the window's appearance.
                adaptsToContent: false
                schemeDark: control.MacOSLook.scheme.dark
                highContrast: control.MacOSLook.scheme.glassContrast
                borders: control.MacOSLook.scheme.glassBorders
                reducedMotion: Aqua.reducedMotion
                glassLook: control.MacOSLook.scheme.glassLook
                radius: parent.radius
            }
        }
    }
}
