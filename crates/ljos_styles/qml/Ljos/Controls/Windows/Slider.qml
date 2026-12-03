// Ljos.Controls.Windows (docs/research/native-styles.md): Slider with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 4px sunken groove filled with the highlight up to the value, tick marks under it where the slider snaps, and an 11x21 plate for a handle. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-sliders.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.Slider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    // The control is as high as its groove's 24px (ctrl-sliders / vis-layout):
    // the plate and the focus rectangle need no more room.
    padding: 0
    hoverEnabled: true
    // The keys of WAI-ARIA's slider pattern, as the range slider has them.
    fullKeyboard: true

    // Ticks are drawn only where the slider snaps, and not when they would
    // be too close to tell apart (ctrl-sliders: ticks at the steps).
    readonly property int tickCount: {
        if (!(stepSize > 0))
            return 0
        const n = Math.round((Math.max(from, to) - Math.min(from, to)) / stepSize) + 1
        return n <= 50 ? n : 0
    }

    handle: Component {
        SliderThumb {
            x: control.leftPadding + (control.horizontal
                                      ? control.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.visualPosition * (control.availableHeight - height))
            horizontal: control.horizontal
            hovered: control.hovered
            pressed: control.pressed
            live: control.enabled
            showsFocus: control.visualFocus
        }
    }

    background: Component {
        SliderGroove {
            x: control.leftPadding
            y: control.topPadding
            width: control.availableWidth
            height: control.availableHeight
            horizontal: control.horizontal
            live: control.enabled
            tickCount: control.tickCount
            // A vertical slider fills from its bottom, where the value starts.
            from: control.horizontal ? 0 : control.visualPosition
            to: control.horizontal ? control.position : 1
            scale: control.horizontal && control.mirrored ? -1 : 1
        }
    }
}
