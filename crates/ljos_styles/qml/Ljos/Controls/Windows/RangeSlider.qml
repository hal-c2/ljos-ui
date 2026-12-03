// Ljos.Controls.Windows (docs/research/native-styles.md): RangeSlider with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the slider's sunken groove, filled with the highlight between two 11x21 plates, each a slider of its own to the keyboard and to a screen reader (WAI-ARIA's multi-thumb slider). Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.RangeSlider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    // As the slider: the groove's own 24px (ctrl-sliders / vis-layout).
    padding: 0
    hoverEnabled: true
    fullKeyboard: true
    Accessible.focusable: true

    readonly property int tickCount: {
        if (!(stepSize > 0))
            return 0
        const n = Math.round((Math.max(from, to) - Math.min(from, to)) / stepSize) + 1
        return n <= 50 ? n : 0
    }

    // What a reader says of each handle's value: the number, to as many
    // places as the step has. An app that means more by it ("$20") says so.
    property string firstValueText: control.valueText(first.value)
    property string secondValueText: control.valueText(second.value)

    function valueText(v) {
        const s = String(control.stepSize)
        const places = control.stepSize > 0 ? (s.split(".")[1] || "").length : 2
        return String(Number(v.toFixed(places)))
    }

    // Each handle may go from the track's end to the other handle, as the
    // pattern has a reader told.
    first.handle: Component {
        SliderThumb {
            x: control.leftPadding + (control.horizontal
                                      ? control.first.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.first.visualPosition * (control.availableHeight - height))
            readonly property real value: control.first.value
            readonly property real minimumValue: Math.min(control.from, control.to)
            readonly property real maximumValue: control.second.value
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.firstValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Minimum %1").arg(control.Accessible.name)
                             : qsTr("Minimum")
            horizontal: control.horizontal
            hovered: control.first.hovered
            pressed: control.first.pressed
            live: control.enabled
            showsFocus: activeFocus && control.visualFocus
        }
    }

    second.handle: Component {
        SliderThumb {
            x: control.leftPadding + (control.horizontal
                                      ? control.second.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.second.visualPosition * (control.availableHeight - height))
            readonly property real value: control.second.value
            readonly property real minimumValue: control.first.value
            readonly property real maximumValue: Math.max(control.from, control.to)
            readonly property real stepSize: control.stepSize > 0 ? control.stepSize : 0.1
            readonly property string valueText: control.secondValueText
            Accessible.name: control.Accessible.name
                             ? qsTr("Maximum %1").arg(control.Accessible.name)
                             : qsTr("Maximum")
            horizontal: control.horizontal
            hovered: control.second.hovered
            pressed: control.second.pressed
            live: control.enabled
            showsFocus: activeFocus && control.visualFocus
        }
    }

    background: Component {
        SliderGroove {
            objectName: "fill"
            x: control.leftPadding
            y: control.topPadding
            width: control.availableWidth
            height: control.availableHeight
            horizontal: control.horizontal
            live: control.enabled
            tickCount: control.tickCount
            // The groove's own fill runs between the two handles.
            from: control.horizontal ? control.first.position : control.second.visualPosition
            to: control.horizontal ? control.second.position : control.first.visualPosition
            scale: control.horizontal && control.mirrored ? -1 : 1
        }
    }
}
