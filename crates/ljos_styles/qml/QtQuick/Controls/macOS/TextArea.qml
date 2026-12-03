// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of TextArea on doc.qt.io, and Apple's
// Human Interface Guidelines ("Text fields", "Scroll views", "Focus and selection").
//
// A text area is a text field with several lines: the same bezel, 4 above
// and below, 6 at the sides. Inside a ScrollView or any Flickable it is
// the view's content and has no bezel of its own (the view or a Frame
// draws the edge).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TextArea {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)
    // DECISION: a TextArea is "in a scroll view" when its parent's parent
    // is a Flickable (the TextArea is a child of the Flickable's content item).
    readonly property bool inView: !!control.parent && !!control.parent.parent
                                   && control.parent.parent.flickableDirection !== undefined

    implicitWidth: Math.max(contentWidth + leftPadding + rightPadding,
                            implicitBackgroundWidth + leftInset + rightInset,
                            placeholder.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(contentHeight + topPadding + bottomPadding,
                             implicitBackgroundHeight + topInset + bottomInset,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    topPadding: 4
    bottomPadding: 4
    leftPadding: 6
    rightPadding: 6

    color: control.enabled ? control.look.text : control.look.disabledControlText
    selectionColor: control.look.selectedTextBackground
    selectedTextColor: control.look.text
    placeholderTextColor: control.look.placeholderText

    // The first child: the background comes after it and lies behind.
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
            implicitWidth: 120
            implicitHeight: control.metrics.fieldHeight
            visible: !control.inView
            look: control.look
            radius: control.metrics.fieldRadius
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }
}
