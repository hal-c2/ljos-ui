// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' slider, with the same members, drawn as WinUI 3's slider.
// Sources: Microsoft's public slider page (learn.microsoft.com/windows/
// apps/design/controls/slider: a 4 px track, a 20 px thumb whose inner dot
// grows under the pointer), the colour page and this repository's
// Ljos.Controls Slider. The thumb and the track are
// QtQuick.Controls.FluentWinUI3.impl's SliderHandle and SliderGroove.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Slider {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    // Room for the ring around the thumb.
    padding: 6
    hoverEnabled: true
    // The keys of WAI-ARIA's slider pattern, as the range slider has them.
    fullKeyboard: true

    handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.visualPosition * (host.availableWidth - width)
                                                              : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2
                                                             : host.visualPosition * (host.availableHeight - height)))
            control: host
            theme: host.FluentLook.scheme.tokens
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
            theme: host.FluentLook.scheme.tokens
            vertical: host.vertical
            progress: host.position
            scale: host.horizontal && host.mirrored ? -1 : 1
        }
    }
}
