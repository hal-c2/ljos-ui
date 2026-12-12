// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' delay button, a button that acts only once it has been
// held for its delay, drawn as WinUI 3's standard button with an accent
// progress fill growing from its start edge. Sources: Microsoft's public
// WinUI 3 button page (learn.microsoft.com/windows/apps/design/controls/
// buttons) and colour documentation. Once it has acted it is an accent
// button, as a toggle button is when on. The fill follows `progress`, which
// the template moves; with reduced motion the template's own progress is
// still the time held: it says how long is left, it is not an ornament.
//
// DECISION: the fill is a softened accent (a third of its strength), so the
// text over it keeps its contrast, and it is a rounded bar rather than a
// clipped one: a clip cuts the focus frame off, and nothing here masks.
// DECISION: Fluent's buttons do not shrink under a press, as Ljos.Controls'
// do not either; the plate's fill says it.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.DelayButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    readonly property color ink: !enabled ? (checked ? host.FluentLook.scheme.textOnAccentDisabled : host.FluentLook.scheme.textDisabled)
                                 : checked ? host.FluentLook.scheme.textOnAccentPrimary
                                 : down ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textPrimary

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 11
    rightPadding: 11
    topPadding: 5
    bottomPadding: 6
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    contentItem: Component {
        Text {
            objectName: "label"
            text: host.text
            font: host.font
            color: host.ink
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    background: Component {
        ControlBackground {
            implicitWidth: 80
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            accent: host.checked

            Rectangle {
                objectName: "held"
                // As wide as it has been held, from the start edge.
                x: host.mirrored ? parent.width - width : 0
                y: 0
                width: host.progress * parent.width
                height: parent.height
                radius: parent.radius
                color: Qt.alpha(host.FluentLook.scheme.accentDefault, 0.35)
                visible: !host.checked && host.progress > 0
            }

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
            }
        }
    }
}
