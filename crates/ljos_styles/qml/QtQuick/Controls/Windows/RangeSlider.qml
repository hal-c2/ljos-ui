// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshot
// of the "Audio" sliders, the RangeSlider page on doc.qt.io and
// Microsoft's slider guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders).
// A slider's groove and 11 by 21 plates, two of them, with the groove
// between them in the highlight (Windows' trackbar selection range).
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.RangeSlider {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    padding: 0

    readonly property int tickCount: {
        if (!(stepSize > 0))
            return 0
        const n = Math.round((Math.abs(to - from)) / stepSize) + 1
        return n <= 50 ? n : 0
    }

    // The handles take the keyboard in turn. To an assistive technology
    // each is a slider of its own (the template names it and steps it);
    // the style says where it is, in the properties `Accessible` reads of
    // a slider.
    Accessible.focusable: true

    first.handle: Component {
        SliderThumb {
            x: Math.round(host.leftPadding + (host.horizontal
                                              ? host.first.visualPosition * (host.availableWidth - width)
                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal
                                             ? (host.availableHeight - height) / 2
                                             : host.first.visualPosition * (host.availableHeight - height)))
            control: host
            horizontal: host.horizontal
            hovered: host.first.hovered
            pressed: host.first.pressed
            live: host.enabled
            showsFocus: activeFocus && host.visualFocus
            readonly property real value: host.first.value
            readonly property real minimumValue: Math.min(host.from, host.to)
            readonly property real maximumValue: Math.max(host.from, host.to)
            // No step size is the step increase() takes without one.
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
        }
    }

    second.handle: Component {
        SliderThumb {
            x: Math.round(host.leftPadding + (host.horizontal
                                              ? host.second.visualPosition * (host.availableWidth - width)
                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal
                                             ? (host.availableHeight - height) / 2
                                             : host.second.visualPosition * (host.availableHeight - height)))
            control: host
            horizontal: host.horizontal
            hovered: host.second.hovered
            pressed: host.second.pressed
            live: host.enabled
            showsFocus: activeFocus && host.visualFocus
            readonly property real value: host.second.value
            readonly property real minimumValue: Math.min(host.from, host.to)
            readonly property real maximumValue: Math.max(host.from, host.to)
            // No step size is the step increase() takes without one.
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
        }
    }

    // The groove's selection runs between the two positions; on a
    // vertical slider they count from the bottom, the groove from the top.
    background: Component {
        SliderGroove {
            x: host.leftPadding + (host.horizontal ? 0 : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : 0)
            implicitWidth: host.horizontal ? 160 : WindowsStyle.sliderHeight
            implicitHeight: host.horizontal ? WindowsStyle.sliderHeight : 160
            width: host.horizontal ? host.availableWidth : implicitWidth
            height: host.horizontal ? implicitHeight : host.availableHeight
            control: host
            horizontal: host.horizontal
            live: host.enabled
            tickCount: host.tickCount
            from: host.horizontal ? host.first.position : 1 - host.second.position
            to: host.horizontal ? host.second.position : 1 - host.first.position
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
