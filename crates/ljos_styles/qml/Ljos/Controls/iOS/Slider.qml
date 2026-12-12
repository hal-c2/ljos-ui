// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls' Slider
// drawn after Apple's Human Interface Guidelines, "Sliders"
// (developer.apple.com/design/human-interface-guidelines/sliders) and the
// pictures on https://doc.qt.io/qt-6/qtquickcontrols-ios.html: a 4-point
// track filled in the tint, and a white 28-point thumb on a soft shadow.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl

T.Slider {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitHandleWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitHandleHeight + topPadding + bottomPadding)

    // Room for the thumb's shadow and focus ring.
    padding: 4
    hoverEnabled: true
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
    // The keys of WAI-ARIA's slider pattern, as the range slider has them.
    fullKeyboard: true

    handle: Component {
        SliderHandle {
            x: control.leftPadding + (control.horizontal
                                      ? control.visualPosition * (control.availableWidth - width)
                                      : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal
                                     ? (control.availableHeight - height) / 2
                                     : control.visualPosition * (control.availableHeight - height))
            pressed: control.pressed
            visualFocus: control.visualFocus
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
        }
    }

    background: Component {
        SliderTrack {
            x: control.leftPadding + (control.horizontal ? 0 : (control.availableWidth - width) / 2)
            y: control.topPadding + (control.horizontal ? (control.availableHeight - height) / 2 : 0)
            width: control.horizontal ? control.availableWidth : implicitWidth
            height: control.horizontal ? implicitHeight : control.availableHeight
            vertical: !control.horizontal
            mirrored: control.horizontal && control.mirrored
            from: 0
            to: control.position
            tint: control.IOSLook.scheme.tint
        }
    }
}
