// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshot
// of the "Audio" sliders, the Slider page on doc.qt.io and Microsoft's
// slider guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders).
// A 4-pixel groove with an 11 by 21 plate on it, 24 pixels high in all;
// when the slider snaps to a step, tick marks run under the groove.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Slider {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    padding: 0

    // A tick for each step, as Windows' trackbar draws them, unless there
    // would be too many to tell apart.
    readonly property int tickCount: {
        if (!(stepSize > 0))
            return 0
        const n = Math.round((Math.abs(to - from)) / stepSize) + 1
        return n <= 50 ? n : 0
    }

    // On whole pixels, where Windows places a trackbar's thumb.
    handle: Component {
        SliderThumb {
            x: Math.round(host.leftPadding + (host.horizontal
                                              ? host.visualPosition * (host.availableWidth - width)
                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal
                                             ? (host.availableHeight - height) / 2
                                             : host.visualPosition * (host.availableHeight - height)))
            control: host
            horizontal: host.horizontal
            hovered: host.hovered
            pressed: host.pressed
            live: host.enabled
            showsFocus: host.visualFocus
        }
    }

    // Windows draws the groove unfilled: the value is the thumb's place.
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
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
