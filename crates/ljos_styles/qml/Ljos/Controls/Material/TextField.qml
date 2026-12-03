// The Material 3 look of Ljós's TextField (CLEAN_ROOM.md), written from
// https://m3.material.io/components/text-fields/specs and the API of
// crates/ljos_controls/qml/Ljos/Controls/TextField.qml, which it keeps.
//
// DECISION: filled, as M3's default; the Ljós TextField has no style switch.
// A filled field (impl/TextContainer.qml) 56 px high, 16 px at the sides,
// radius 4 on its top corners, an active indicator along the bottom (2 px and
// primary while focused). The placeholder text is the label: it rests in the
// field and floats to 12 px (impl/FloatingPlaceholder.qml) once the field is
// focused or has text. Caret primary, selection primary at .3.
// DECISION: the Ljós TextField has no error flag, so a field is in error
// (error colours) when it has text its validator does not accept.
// DECISION: no focus ring: a text field shows focus by its 2 px indicator.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

T.TextField {
    id: control

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    readonly property bool labelled: placeholderText !== ""
    readonly property bool floating: activeFocus || length > 0 || preeditText !== ""
    readonly property bool invalid: length > 0 && !acceptableInput

    // 16 above the text where a label floats over it, 8 below.
    leftPadding: MaterialTheme.spacingLarge
    rightPadding: MaterialTheme.spacingLarge
    topPadding: labelled ? 16 : 8
    bottomPadding: 8
    hoverEnabled: true

    font.pixelSize: MaterialTheme.bodyLarge
    color: enabled ? MaterialTheme.onSurface : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)
    selectionColor: MaterialTheme.alpha(MaterialTheme.primary, 0.3)
    selectedTextColor: MaterialTheme.onSurface
    placeholderTextColor: MaterialTheme.onSurfaceVariant
    verticalAlignment: TextInput.AlignVCenter

    cursorDelegate: Component {
        Rectangle {
            width: 2
            color: control.invalid ? MaterialTheme.error : MaterialTheme.primary
            visible: control.activeFocus && !control.readOnly && control.selectionStart === control.selectionEnd
        }
    }

    // The label: first child, so the background lies behind it.
    FloatingPlaceholder {
        id: placeholder
        x: control.leftPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        restY: control.topPadding + (control.availableHeight - implicitHeight) / 2
        filled: true
        floating: control.floating
        visible: control.labelled
        text: control.placeholderText
        font.family: control.font.family
        font.pixelSize: restSize
        color: control.invalid ? MaterialTheme.error
             : control.activeFocus ? MaterialTheme.primary : control.placeholderTextColor
    }

    background: Component {
        TextContainer {
            implicitWidth: 200
            implicitHeight: MaterialTheme.fieldHeight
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
