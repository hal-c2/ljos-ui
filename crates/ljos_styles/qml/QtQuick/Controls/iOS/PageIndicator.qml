// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Page controls" (developer.apple.com/design/human-interface-guidelines/page-controls), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.PageIndicator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    spacing: IOSStyle.pageDotSpacing

    delegate: Component {
        // A 44-point tall target when the dots can be tapped.
        Item {
            required property int index

            implicitWidth: IOSStyle.pageDot
            implicitHeight: host.interactive ? IOSStyle.minimumTarget : IOSStyle.pageDot

            Rectangle {
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                width: IOSStyle.pageDot
                height: IOSStyle.pageDot
                radius: width / 2
                color: index === host.currentIndex ? IOSStyle.label : IOSStyle.tertiaryLabel
                opacity: pressed ? IOSStyle.pressedOpacity : 1

                Behavior on color { ColorAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
                Behavior on opacity { NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic } }
            }
        }
    }

    contentItem: Component {
        Row {
            spacing: host.spacing
        }
    }
}
