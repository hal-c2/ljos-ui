// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Steppers" (developer.apple.com/design/human-interface-guidelines/steppers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
// One half of a UIStepper: 47 x 32, a "−" or "+" drawn with rectangles in
// the label colour, on tertiarySystemFill (a darker gray while pressed).
// Only the outer corners are round; the left half draws the 1-point
// separator on its inner edge.
import QtQuick
import QtQuick.Controls.iOS.impl

Rectangle {
    id: half

    property bool plus: false
    property bool leftSide: true
    property bool pressed: false
    // A half that can go no further shows a tertiaryLabel glyph.
    property bool stepEnabled: true
    property bool visualFocus: false

    implicitWidth: IOSStyle.stepperWidth / 2
    implicitHeight: IOSStyle.stepperHeight
    radius: IOSStyle.buttonRadius
    color: pressed ? (IOSStyle.dark ? IOSStyle.systemGray5 : IOSStyle.systemGray4)
                   : IOSStyle.tertiarySystemFill
    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    Behavior on color { ColorAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }

    // Squares the corners on the side that meets the other half.
    Rectangle {
        x: half.leftSide ? parent.width - width : 0
        width: IOSStyle.buttonRadius
        height: parent.height
        color: parent.color
    }
    Rectangle {
        visible: half.leftSide
        x: parent.width - width
        y: (parent.height - height) / 2
        width: IOSStyle.separatorWidth
        height: parent.height / 2
        color: IOSStyle.separator
    }
    Rectangle {
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 13
        height: 2
        radius: 1
        color: half.stepEnabled ? IOSStyle.label : IOSStyle.tertiaryLabel
    }
    Rectangle {
        visible: half.plus
        x: (parent.width - width) / 2
        y: (parent.height - height) / 2
        width: 2
        height: 13
        radius: 1
        color: half.stepEnabled ? IOSStyle.label : IOSStyle.tertiaryLabel
    }
    FocusRing {
        cornerRadius: half.radius
        shown: half.visualFocus
    }
}
