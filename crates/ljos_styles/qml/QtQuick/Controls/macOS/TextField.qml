// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of TextField on doc.qt.io, and Apple's
// Human Interface Guidelines ("Text fields", "Focus and selection").
//
// A text field is a 22-point-high well in the control background with a
// hairline edge; the focus ring shows whenever it has the focus, not only
// from the keyboard, as on macOS.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TextField {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    // A background with a width of its own decides; without one the field
    // is as wide as what it shows.
    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    topPadding: 4
    bottomPadding: 4
    leftPadding: 6
    rightPadding: 6

    color: control.enabled ? control.look.text : control.look.disabledControlText
    selectionColor: control.look.selectedTextBackground
    // macOS shades the selection and keeps the text colour.
    selectedTextColor: control.look.text
    placeholderTextColor: control.look.placeholderText
    verticalAlignment: TextInput.AlignVCenter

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
            look: control.look
            radius: control.metrics.fieldRadius
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }
}
