// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Pickers": date pickers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// Weekday letters in caption type: 13pt semibold, tertiaryLabel.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.AbstractDayOfWeekRow {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6
    topPadding: 6
    bottomPadding: 6

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.family: host.font.family
            font.pixelSize: IOSStyle.footnoteSize
            font.weight: Font.DemiBold
            color: IOSStyle.tertiaryLabel
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
