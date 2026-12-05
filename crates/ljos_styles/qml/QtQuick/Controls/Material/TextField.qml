// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html (Material.containerStyle)
// and Material 3's text field specs
// (https://m3.material.io/components/text-fields/specs), with the numbers
// features/controls/styles.feature measured on qml6: 120 × 56, padding 8 top
// and bottom and 16 at the sides.
//
// Filled (the default) or outlined as `Material.containerStyle` says, both
// drawn by impl/TextContainer.qml. The placeholder text is the label: it
// rests in the field and floats up (impl/FloatingPlaceholder.qml) once the
// field is focused or has text.
//
// DECISION: a filled field with a label takes 8 px more of top padding so
// the text keeps clear of the floating label; one without a label keeps the
// measured 8. The selection is the accent at 40 % under the text's own
// colour; the caret is the accent, 2 px wide.
// DECISION: an outlined label floats over the top edge, past the field's
// bounds by half its height (Qt's docs: it "needs room above the
// control"). Unclipped, that room is the author's, as in Qt; a field that
// clips would cut the label in half, so it makes the room itself: a top
// inset of half the floated label, the outline and the text moved down by
// it.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.TextField {
    id: control

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark
    readonly property bool __filled: control.Material.containerStyle === Material.Filled
    readonly property bool __labelled: control.placeholderText !== ""
    readonly property bool __floating: control.activeFocus || control.length > 0 || control.preeditText !== ""

    // The room an outlined label needs above the outline, kept inside the
    // field only when it clips.
    topInset: !__filled && __labelled && clip
              ? Math.ceil(placeholder.implicitHeight * placeholder.floatScale / 2) : 0
    topPadding: (__filled && __labelled ? 16 : 8) + topInset
    bottomPadding: 8
    leftPadding: 16
    rightPadding: 16

    color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
    selectionColor: Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0.4)
    selectedTextColor: control.color
    placeholderTextColor: control.Material.hintTextColor
    verticalAlignment: TextInput.AlignVCenter

    cursorDelegate: Component {
        Rectangle {
            width: 2
            color: control.Material.accent
            visible: control.activeFocus && !control.readOnly && control.selectionStart === control.selectionEnd
        }
    }

    // The label: first child, so the background lies behind it.
    FloatingPlaceholder {
        id: placeholder
        x: control.leftPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        // A text field is a text input, not a control: it has no
        // availableHeight, so the height inside its paddings is its own.
        restY: control.topPadding + (control.height - control.topPadding - control.bottomPadding - implicitHeight) / 2
        filled: control.__filled
        floatY: control.__filled ? 8
                                 : control.topInset - placeholder.implicitHeight * placeholder.floatScale / 2
        floating: control.__floating
        visible: control.placeholderText !== ""
        text: control.placeholderText
        font.family: control.font.family
        font.pixelSize: restSize
        color: control.activeFocus ? control.Material.accent : control.placeholderTextColor
        renderType: control.renderType
    }

    background: Component {
        TextContainer {
            implicitWidth: 120
            implicitHeight: control.Material.textFieldHeight
            filled: control.__filled
            focused: control.activeFocus
            hovered: control.hovered
            enabled: control.enabled
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            fillColor: M3.surfaceContainerHighest(control.__dark)
            lineColor: M3.onSurfaceVariant(control.__dark)
            hoverLineColor: M3.onSurface(control.__dark)
            focusColor: control.Material.accent
            ink: M3.onSurface(control.__dark)
            gapX: placeholder.x
            gapWidth: !control.__filled && control.__floating && control.__labelled ? placeholder.floatedWidth : 0
            gapColor: control.Material.background
        }
    }
}
