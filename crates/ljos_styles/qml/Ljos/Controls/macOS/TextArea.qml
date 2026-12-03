// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS multi-line text
// field, the API of Ljos.Controls' TextArea (its `scrolled` included).
// CLEAN_ROOM.md: written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and Apple's Human Interface Guidelines ("Text fields", "Scroll views",
// "Focus and selection"). A FieldBezel ground; in a scroll view or a
// flickable the area is the view's content and draws none, as an edge on it
// would scroll away with the text.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TextArea {
    id: control

    // Whether the area is the content of a view that scrolls it.
    readonly property bool scrolled: parent !== null && parent.parent !== null
                                     && parent.parent.contentItem === parent
                                     && parent.parent.contentY !== undefined

    implicitWidth: Math.max(contentWidth + leftPadding + rightPadding,
                            implicitBackgroundWidth + leftInset + rightInset,
                            placeholder.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(contentHeight + topPadding + bottomPadding,
                             implicitBackgroundHeight + topInset + bottomInset,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    padding: 4
    leftPadding: 6
    rightPadding: 6
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    color: enabled ? MacOSTheme.text : MacOSTheme.disabledControlText
    selectionColor: MacOSTheme.selectedTextBackground
    selectedTextColor: MacOSTheme.text
    placeholderTextColor: MacOSTheme.placeholderText

    Text {
        id: placeholder
        x: control.leftPadding
        y: control.topPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        height: control.height - (control.topPadding + control.bottomPadding)

        text: control.placeholderText
        font: control.font
        color: control.placeholderTextColor
        verticalAlignment: control.verticalAlignment
        horizontalAlignment: control.horizontalAlignment
        visible: !control.length && !control.preeditText
                 && (!control.activeFocus || control.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
    }

    background: Component {
        FieldBezel {
            implicitWidth: 200
            implicitHeight: MacOSTheme.metrics.fieldHeight * 3
            visible: !control.scrolled
            look: MacOSTheme
            radius: MacOSTheme.metrics.fieldRadius
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }
}
