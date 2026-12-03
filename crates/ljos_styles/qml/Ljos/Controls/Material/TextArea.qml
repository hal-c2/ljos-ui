// The Material 3 look of Ljós's TextArea (CLEAN_ROOM.md), written from
// https://m3.material.io/components/text-fields/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/TextArea.qml, which it keeps.
//
// A filled text field of many lines (see TextField.qml): at least two field
// heights, 16 px padding, the label floats over the first line. In a scroll
// view or a flickable (`scrolled`) the area is the view's content and draws
// no container, as in Ljos.Controls.
// DECISION: filled; no style switch in the Ljós API. A field is in error
// when it has text its validator does not accept.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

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

    readonly property bool labelled: placeholderText !== ""
    readonly property bool floating: activeFocus || length > 0 || preeditText !== ""
    readonly property bool invalid: length > 0 && !acceptableInput

    leftPadding: MaterialTheme.spacingLarge
    rightPadding: MaterialTheme.spacingLarge
    topPadding: labelled && !scrolled ? 24 : 16
    bottomPadding: MaterialTheme.spacingLarge
    hoverEnabled: true

    font.pixelSize: MaterialTheme.bodyLarge
    color: enabled ? MaterialTheme.onSurface : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)
    selectionColor: MaterialTheme.alpha(MaterialTheme.primary, 0.3)
    selectedTextColor: MaterialTheme.onSurface
    placeholderTextColor: MaterialTheme.onSurfaceVariant
    verticalAlignment: TextEdit.AlignTop

    cursorDelegate: Component {
        Rectangle {
            width: 2
            color: control.invalid ? MaterialTheme.error : MaterialTheme.primary
            visible: control.activeFocus && !control.readOnly && control.selectionStart === control.selectionEnd
        }
    }

    // The label: first child, so the background lies behind it. In a view
    // there is no container to float it over, so it only rests, as a
    // placeholder, and goes once there is text.
    FloatingPlaceholder {
        id: placeholder
        x: control.leftPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        restY: control.topPadding
        filled: true
        floating: control.floating && !control.scrolled
        visible: control.labelled && !(control.scrolled && control.floating)
        text: control.placeholderText
        wrapMode: Text.NoWrap
        font.family: control.font.family
        font.pixelSize: restSize
        color: control.invalid ? MaterialTheme.error
             : control.activeFocus ? MaterialTheme.primary : control.placeholderTextColor
    }

    background: Component {
        TextContainer {
            implicitWidth: 200
            implicitHeight: MaterialTheme.fieldHeight * 2
            visible: !control.scrolled
            filled: true
            focused: control.activeFocus
            hovered: control.hovered
            enabled: control.enabled
            error: control.invalid
            radius: MaterialTheme.shapeExtraSmall
            fillColor: MaterialTheme.surfaceContainerHighest
            lineColor: MaterialTheme.onSurfaceVariant
            hoverLineColor: MaterialTheme.onSurface
            focusColor: MaterialTheme.primary
            errorColor: MaterialTheme.error
            ink: MaterialTheme.onSurface
        }
    }
}
