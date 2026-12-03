// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-textarea.html,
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
// DECISION: the text starts at the top (it is several lines): 16 px of top
// and bottom padding, and a filled area with a label 24 at the top so the
// first line keeps clear of the floated label, which rests on that line. The selection is the accent at 40 % under the text's own
// colour; the caret is the accent, 2 px wide.
// DECISION: an outlined label floats over the top edge, past the field's
// bounds by half its height, unclipped (Qt's docs: it "needs room above the
// control"); the author leaves it, as in Qt.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.TextArea {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            placeholder.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    readonly property bool __dark: control.Material.theme === Material.Dark
    readonly property bool __filled: control.Material.containerStyle === Material.Filled
    readonly property bool __labelled: control.placeholderText !== ""
    readonly property bool __floating: control.activeFocus || control.length > 0 || control.preeditText !== ""

    topPadding: __filled && __labelled ? 24 : 16
    bottomPadding: 16
    leftPadding: 16
    rightPadding: 16

    color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
    selectionColor: Qt.rgba(control.Material.accent.r, control.Material.accent.g, control.Material.accent.b, 0.4)
    selectedTextColor: control.color
    placeholderTextColor: control.Material.hintTextColor
    verticalAlignment: TextEdit.AlignTop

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
        restY: control.topPadding
        filled: control.__filled
        floating: control.__floating
        visible: control.placeholderText !== ""
        text: control.placeholderText
        wrapMode: Text.NoWrap
        font.family: control.font.family
        font.pixelSize: restSize
        color: control.activeFocus ? control.Material.accent : control.placeholderTextColor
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
