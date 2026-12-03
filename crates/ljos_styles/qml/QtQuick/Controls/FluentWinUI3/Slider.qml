// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Slider
// page, and Microsoft's public WinUI 3 design documentation of sliders
// (learn.microsoft.com/windows/apps/design/controls/slider): a 4 px track
// filled with the accent up to a 20 px thumb whose inner dot grows under
// the pointer.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Slider {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    padding: 6

    handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.visualPosition * (host.availableWidth - width)
                                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2
                                                             : host.visualPosition * (host.availableHeight - height)))
            control: host
            pressed: host.pressed
        }
    }

    // The track runs from the thumb's middle at one end to its middle at
    // the other, so the fill ends under the thumb's centre.
    background: Component {
        SliderGroove {
            readonly property real inset: host.handle ? (host.horizontal ? host.handle.width : host.handle.height) / 2 : 0
            x: host.leftPadding + (host.horizontal ? inset : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : inset)
            width: host.horizontal ? host.availableWidth - 2 * inset : implicitWidth
            height: host.horizontal ? implicitHeight : host.availableHeight - 2 * inset
            control: host
            vertical: host.vertical
            progress: host.position
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
