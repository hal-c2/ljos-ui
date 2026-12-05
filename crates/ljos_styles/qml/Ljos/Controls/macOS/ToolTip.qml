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
    padding: MacOSTheme.spacingSmall
    horizontalPadding: 6
    font.pixelSize: MacOSTheme.fontSizeSmall

    enter: PopupEnter {}
    exit: PopupExit {}

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: MacOSTheme.toolTipText
        }
    }

    background: Component {
        Rectangle {
            radius: Aqua.toolTipRadius
            color: MacOSTheme.glass ? "transparent" : MacOSTheme.toolTipBackground
            border.width: MacOSTheme.glass ? 0 : 0.5
            border.color: MacOSTheme.separator

            // Liquid Glass (macOS 26; docs/research/liquid-glass.md §5).
            // DECISION: a tooltip is the medium tier, a popover's: it
            // floats over content as one does.
            Glass {
                anchors.fill: parent
                visible: MacOSTheme.glass
                size: LiquidGlass.medium
                // Apple's macOS glass keeps the window's appearance.
                adaptsToContent: false
                schemeDark: MacOSTheme.dark
                highContrast: MacOSTheme.glassContrast
                borders: MacOSTheme.glassBorders
                reducedMotion: Aqua.reducedMotion
                glassLook: MacOSTheme.glassLook
                radius: parent.radius
            }
        }
    }
}
