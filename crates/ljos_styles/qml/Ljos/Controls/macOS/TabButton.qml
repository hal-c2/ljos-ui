// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS tab, a segment of
// a segmented control, the API of Ljos.Controls' TabButton. CLEAN_ROOM.md:
// written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html and
// Apple's Human Interface Guidelines ("Segmented controls", "Tab views").
//
// DECISION: the current tab is raised on the strip, drawn by `Segment`; a
// hairline separates it from the next unless one of them is current. The
// text is `label` in each, as a segment's is; a tab keeps its text's own
// width. The tab that ends the strip draws no separator after it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TabButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    // The accent-filled selection of Liquid Glass (impl/Segment.qml) takes
    // the text on the accent.
    readonly property color ink: !enabled ? MacOSTheme.disabledControlText
                                 : MacOSTheme.glass && checked && !down ? MacOSTheme.accentText
                                 : MacOSTheme.label

    // Its own width, so the bar does not share its width out among the
    // tabs: a tab is as wide as what it says. With Liquid Glass on, every
    // segment of a bar is as wide as its widest (TabBar.qml).
    width: MacOSTheme.glass && T.TabBar.tabBar && T.TabBar.tabBar.segmentWidth !== undefined
           ? T.TabBar.tabBar.segmentWidth : implicitWidth
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // With Liquid Glass on, a glass button's padding beside the text: 12
    // at the regular size, as Apple's segments measure ("Three", 35 wide,
    // in a 59-point segment).
    horizontalPadding: MacOSTheme.glass ? MacOSTheme.metrics.buttonPadding : MacOSTheme.spacing + 2
    verticalPadding: (contentItem && contentItem.iconOverText !== undefined
                      ? contentItem.iconOverText === true
                      : display === T.AbstractButton.TextUnderIcon) ? MacOSTheme.spacing / 2 : 0
    spacing: MacOSTheme.spacingSmall
    icon.width: MacOSTheme.iconSizeSmall
    icon.height: MacOSTheme.iconSizeSmall
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool showsIcon: control.display !== T.AbstractButton.TextOnly
                                              || control.text.length === 0
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool iconOverText: (glyphShown || pictureShown) && textShown
                                                 && control.display === T.AbstractButton.TextUnderIcon
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            Grid {
                id: row
                anchors.centerIn: parent
                columns: (content.glyphShown || content.pictureShown) && content.textShown && !content.iconOverText ? 2 : 1
                columnSpacing: control.spacing
                rowSpacing: control.spacing
                horizontalItemAlignment: Grid.AlignHCenter
                verticalItemAlignment: Grid.AlignVCenter
                layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                LayoutMirroring.enabled: false

                Icon {
                    id: glyph
                    objectName: "glyph"
                    visible: content.glyphShown
                    name: control.iconName
                    size: MacOSTheme.iconSizeSmall
                    color: control.ink
                }

                IconLabel {
                    id: picture
                    objectName: "picture"
                    visible: content.pictureShown
                    color: control.ink
                }

                Text {
                    id: label
                    objectName: "label"
                    visible: content.textShown
                    horizontalAlignment: Text.AlignHCenter
                    text: control.text
                    font: control.font
                    color: control.ink
                    elide: Text.ElideRight
                }
            }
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
        Segment {
            implicitWidth: MacOSTheme.metrics.segmentHeight
            implicitHeight: MacOSTheme.metrics.segmentHeight
            look: MacOSTheme
            selected: control.checked
            down: control.down
            pressX: control.pressX
            pressY: control.pressY
            focusShown: control.visualFocus
            radius: MacOSTheme.boxRadius
            mirrored: control.mirrored
            separatorAfter: control.T.TabBar.tabBar ? control.T.TabBar.index !== control.T.TabBar.tabBar.count - 1 : false
            opacity: control.enabled ? 1 : 0.5
        }
    }
}
