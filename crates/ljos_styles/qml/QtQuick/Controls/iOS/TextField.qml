// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Text fields" (developer.apple.com/design/human-interface-guidelines/text-fields), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

// DECISION: no cursorDelegate; the field's own caret is used (Basic has none either).
T.TextField {
    id: host

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    padding: 8
    leftPadding: 10
    rightPadding: 10

    color: host.palette.text
    selectionColor: IOSStyle.alpha(host.palette.accent, 0.3)
    selectedTextColor: host.palette.text
    placeholderTextColor: host.palette.placeholderText
    verticalAlignment: TextInput.AlignVCenter

    Text {
        id: placeholder

        x: host.leftPadding
        y: host.topPadding
        width: host.width - (host.leftPadding + host.rightPadding)
        height: host.height - (host.topPadding + host.bottomPadding)

        text: host.placeholderText
        font: host.font
        color: host.placeholderTextColor
        verticalAlignment: host.verticalAlignment
        horizontalAlignment: host.horizontalAlignment
        visible: !host.length && !host.preeditText
                 && (!host.activeFocus || host.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
    }

    background: Component {
        FieldBackground {
            implicitHeight: IOSStyle.fieldHeight
            visualFocus: host.visualFocus
            opacity: host.enabled ? 1 : IOSStyle.disabledOpacity
        }
    }
}
