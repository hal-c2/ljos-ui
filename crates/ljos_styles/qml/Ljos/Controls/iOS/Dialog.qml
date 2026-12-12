// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Dialog drawn after Apple's Human Interface Guidelines, "Alerts": 270 wide, radius 14, a centred semibold title, buttons along the bottom under hairlines; it comes in from 1.1 to 1 with a fade.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl as I
import Ljos.Controls.iOS.impl

T.Dialog {
    id: control

    implicitWidth: Math.max(control.IOSLook.scheme.alertWidth,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: control.IOSLook.scheme.spacingLarge
    topPadding: control.IOSLook.scheme.spacing
    spacing: 0

    enter: I.PopupEnter { fromScale: 1.1 }
    exit: null

    T.Overlay.modal: I.PopupShade {}
    T.Overlay.modeless: I.PopupShade { modal: false }

    background: Component {
        Platter {
            radius: control.IOSLook.scheme.alertRadius
            color: control.IOSLook.scheme.elevatedBackground
            translucency: 0.1
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook

            // The hairline above the buttons. It is drawn here, not in the
            // footer: the footer stays the DialogButtonBox itself, and an
            // item declared inside that container would become one of its
            // buttons' slots.
            Rectangle {
                readonly property bool shown: control.footer !== null && control.footer.visible
                visible: shown
                y: shown ? control.footer.y - control.topInset : 0
                width: parent.width
                height: 1
                color: control.IOSLook.scheme.separator
            }
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + control.IOSLook.scheme.spacingLarge * 2
            implicitHeight: label.implicitHeight + control.IOSLook.scheme.spacingLarge + control.IOSLook.scheme.spacing

            Text {
                id: label
                objectName: "title"
                x: control.IOSLook.scheme.spacingLarge
                y: control.IOSLook.scheme.spacingLarge
                width: parent.width - control.IOSLook.scheme.spacingLarge * 2
                text: control.title
                font.pixelSize: control.IOSLook.scheme.fontSize
                font.weight: Font.DemiBold
                color: control.IOSLook.scheme.label
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
        }
    }

    // The footer is the DialogButtonBox itself, as in Ljos.Controls, so
    // the template hands it standardButtons and its accepted/rejected.
    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
