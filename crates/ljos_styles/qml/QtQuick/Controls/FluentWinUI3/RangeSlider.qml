// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// RangeSlider page, and Microsoft's public WinUI 3 design documentation of
// sliders (learn.microsoft.com/windows/apps/design/controls/slider): the
// slider's 4 px track and 20 px thumbs, the accent filling between the two.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.RangeSlider {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding)

    padding: 6

    // The handles take the keyboard in turn. To an assistive technology
    // each is a slider of its own (the template names it and steps it);
    // the style says where it is, in the properties `Accessible` reads of
    // a slider.
    Accessible.focusable: true

    first.handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.first.visualPosition * (host.availableWidth - width)
                                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2
                                                             : host.first.visualPosition * (host.availableHeight - height)))
            readonly property real value: host.first.value
            readonly property real minimumValue: Math.min(host.from, host.to)
            readonly property real maximumValue: Math.max(host.from, host.to)
            // No step size is the step increase() takes without one.
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
            control: host
            pressed: host.first.pressed
            hovered: host.enabled && host.first.hovered
        }
    }

    second.handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.second.visualPosition * (host.availableWidth - width)
                                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2
                                                             : host.second.visualPosition * (host.availableHeight - height)))
            readonly property real value: host.second.value
            readonly property real minimumValue: Math.min(host.from, host.to)
            readonly property real maximumValue: Math.max(host.from, host.to)
            readonly property real stepSize: host.stepSize > 0 ? host.stepSize : 0.1
            control: host
            pressed: host.second.pressed
            hovered: host.enabled && host.second.hovered
        }
    }

    // The track runs from the first thumb's middle to the second's, as
    // Slider's does, and its fill is the share between the two.
    background: Component {
        SliderGroove {
            readonly property real inset: host.first.handle ? (host.horizontal ? host.first.handle.width : host.first.handle.height) / 2 : 0
            x: host.leftPadding + (host.horizontal ? inset : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : inset)
            width: host.horizontal ? host.availableWidth - 2 * inset : implicitWidth
            height: host.horizontal ? implicitHeight : host.availableHeight - 2 * inset
            control: host
            vertical: host.vertical
            offset: host.first.position
            progress: host.second.position
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
