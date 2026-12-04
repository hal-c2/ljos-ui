// Ljos.Controls.Windows (docs/research/native-styles.md): TabButton with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a tab on the button face with a 1px border on its top and sides, the current one two pixels taller on the window colour and open at the bottom into the page. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tabs.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Windows.impl

T.TabButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    // The current tab is told by its raised shape and its weight, not by
    // dimming the others, so every tab's text is the text colour.
    readonly property color ink: enabled ? WindowsTheme.buttonText : WindowsTheme.grayText

    // Its own width, so the bar does not share its width out among the
    // tabs: a tab is as wide as what it says.
    width: implicitWidth
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: WindowsTheme.spacing + 1
    // One line is centred in the strip's height; the icon over the text is
    // taller, so the tab grows to it and keeps half a spacing above and below.
    // With only one of the two shown it is one line, whatever the display.
    // Content says whether it draws the icon over the text with
    // `iconOverText`, as the style's own does; for content a caller gives
    // that does not say, the display decides.
    verticalPadding: (contentItem && contentItem.iconOverText !== undefined
                      ? contentItem.iconOverText === true
                      : display === T.AbstractButton.TextUnderIcon) ? WindowsTheme.spacingSmall : 2
    spacing: WindowsTheme.spacingSmall
    // The picture is made no larger than the style's icons unless the tab
    // is given its own size.
    icon.width: WindowsTheme.iconSizeSmall
    icon.height: WindowsTheme.iconSizeSmall
    hoverEnabled: true

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool showsIcon: control.display !== T.AbstractButton.TextOnly
                                              || control.text.length === 0
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // tab still asks for the room it takes once shown.
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            // The icon over the text, both shown, as `row` lays them out.
            readonly property bool iconOverText: (glyphShown || pictureShown) && textShown
                                                 && control.display === T.AbstractButton.TextUnderIcon
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            // One row, or the icon over the text in one column, each part
            // placed as a grid of them would: centred across the line it
            // is in, and in a row from the far edge when the tab is
            // mirrored. Placed by hand, the room it takes is the parts'
            // and the spacing between them, with no grid's count of cells
            // to keep in step with what is shown.
            Item {
                id: row
                anchors.centerIn: parent
                readonly property bool iconIn: content.glyphShown || content.pictureShown
                readonly property real iconWidth: content.glyphShown ? glyph.width : picture.width
                readonly property real iconHeight: content.glyphShown ? glyph.height : picture.height
                readonly property bool beside: iconIn && content.textShown && !content.iconOverText
                implicitWidth: beside ? iconWidth + control.spacing + label.width
                               : Math.max(iconIn ? iconWidth : 0, content.textShown ? label.width : 0)
                implicitHeight: content.iconOverText ? iconHeight + control.spacing + label.height
                                : Math.max(iconIn ? iconHeight : 0, content.textShown ? label.height : 0)

                Icon {
                    id: glyph
                    objectName: "glyph"
                    x: row.beside ? (control.mirrored ? row.width - width : 0) : (row.width - width) / 2
                    y: content.iconOverText ? 0 : (row.height - height) / 2
                    visible: content.glyphShown
                    name: control.iconName
                    size: WindowsTheme.iconSizeSmall
                    color: control.ink
                }

                // Text-less, it is the icon alone, taken from the tab or the
                // action it follows, no larger than the style's icons.
                IconLabel {
                    id: picture
                    objectName: "picture"
                    x: row.beside ? (control.mirrored ? row.width - width : 0) : (row.width - width) / 2
                    y: content.iconOverText ? 0 : (row.height - height) / 2
                    visible: content.pictureShown
                    color: control.ink
                }

                Text {
                    id: label
                    objectName: "label"
                    x: row.beside ? (control.mirrored ? 0 : row.width - width) : (row.width - width) / 2
                    y: content.iconOverText ? row.height - height : (row.height - height) / 2
                    visible: content.textShown
                    // As wide as the heavier text, so a tab keeps its
                    // width as it becomes current and the strip stays put.
                    width: Math.max(implicitWidth, Math.ceil(heavy.advanceWidth))
                    horizontalAlignment: Text.AlignHCenter
                    text: control.text
                    font.family: control.font.family
                    font.pixelSize: control.font.pixelSize
                    font.weight: control.checked ? Font.DemiBold : control.font.weight
                    color: control.ink
                    elide: Text.ElideRight

                    TextMetrics {
                        id: heavy
                        font.family: control.font.family
                        font.pixelSize: control.font.pixelSize
                        font.weight: Font.DemiBold
                        text: control.text
                    }
                }
            }
            // Where the picture would not be shown it loads nothing, as a
            // button's does (Button.qml says why it is not its own source).
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: control.iconName.length > 0
                      || control.display === T.AbstractButton.TextOnly && control.text.length > 0
            }
        }
    }

    background: Component {
        // The tab is drawn 2px taller than its neighbours at the top when
        // current (ctrl-tabs); the extra grows up into the bar's padding.
        Item {
            id: tab
            implicitWidth: WindowsTheme.controlHeight
            implicitHeight: WindowsTheme.controlHeight
            readonly property real lift: control.checked ? 2 : 0

            Rectangle {
                x: 0
                y: -tab.lift
                width: parent.width
                height: parent.height + tab.lift
                color: control.checked ? WindowsTheme.window
                       : control.down ? WindowsTheme.buttonPressed
                       : control.hovered ? WindowsTheme.buttonHover : WindowsTheme.buttonFace
                border.width: 1
                border.color: control.enabled ? WindowsTheme.border : WindowsTheme.disabledBorder
            }
            // Open at the bottom when current: a window-coloured bar over
            // the border line that would close it and the bar's line below.
            Rectangle {
                objectName: "open"
                x: 1
                y: parent.height - 1
                width: parent.width - 2
                height: 1
                color: WindowsTheme.window
                visible: control.checked
            }
            FocusFrame {
                objectName: "focusRing"
                inset: 3
                visible: control.visualFocus
            }
        }
    }
}
