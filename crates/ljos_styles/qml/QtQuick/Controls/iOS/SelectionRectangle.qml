// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Text fields and text views": selection), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The text-selection look: a tint knob, a 12pt circle on a 2pt stem, at
// each end. The top-left one's knob is above its stem, the bottom-right's below.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.SelectionRectangle {
    id: host

    // The handle is the knob and its stem; the stem lies on the
    // selection's edge, the knob beyond it.
    topLeftHandle: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 28
            Rectangle {
                x: (parent.width - width) / 2
                y: parent.height / 2
                width: 2
                height: parent.height / 2
                color: host.palette.accent
            }
            Rectangle {
                x: (parent.width - width) / 2
                y: parent.height / 2 - height
                width: 12
                height: 12
                radius: 6
                color: host.palette.accent
            }
        }
    }

    bottomRightHandle: Component {
        Item {
            implicitWidth: 28
            implicitHeight: 28
            Rectangle {
                x: (parent.width - width) / 2
                width: 2
                height: parent.height / 2
                color: host.palette.accent
            }
            Rectangle {
                x: (parent.width - width) / 2
                y: parent.height / 2
                width: 12
                height: 12
                radius: 6
                color: host.palette.accent
            }
        }
    }
}
