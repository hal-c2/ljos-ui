// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Sliders" (developer.apple.com/design/human-interface-guidelines/sliders), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.RangeSlider {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            first.implicitHandleWidth + leftPadding + rightPadding,
                            horizontal ? 0 : IOSStyle.minimumTarget)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             first.implicitHandleHeight + topPadding + bottomPadding,
                             horizontal ? IOSStyle.minimumTarget : 0)

    padding: 0
    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    first.handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.first.visualPosition * (host.availableWidth - width) : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : host.first.visualPosition * (host.availableHeight - height)))
            pressed: host.first.pressed
            visualFocus: host.visualFocus && host.first.handle && host.first.handle.activeFocus
        }
    }

    second.handle: Component {
        SliderHandle {
            x: Math.round(host.leftPadding + (host.horizontal ? host.second.visualPosition * (host.availableWidth - width) : (host.availableWidth - width) / 2))
            y: Math.round(host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : host.second.visualPosition * (host.availableHeight - height)))
            pressed: host.second.pressed
            visualFocus: host.visualFocus && host.second.handle && host.second.handle.activeFocus
        }
    }

    background: Component {
        SliderTrack {
            x: host.leftPadding + (host.horizontal ? 0 : (host.availableWidth - width) / 2)
            y: host.topPadding + (host.horizontal ? (host.availableHeight - height) / 2 : 0)
            width: host.horizontal ? host.availableWidth : implicitWidth
            height: host.horizontal ? implicitHeight : host.availableHeight
            vertical: host.vertical
            mirrored: host.mirrored
            from: host.first.position
            to: host.second.position
            tint: host.palette.accent
        }
    }
}
