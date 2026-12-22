// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-tumbler.html and
// https://doc.qt.io/qt-6/qtquickcontrols-material.html, and from Material 3's
// time picker dial guidance (https://m3.material.io/components/time-pickers).
//
// The row in the middle is the chosen one, in the foreground colour; the
// others are in the secondary text colour and fade out towards the ends, as
// far as the visible rows reach.
import QtQuick
import QtQuick.Controls.Material
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.Tumbler {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    delegate: Text {
        required property var modelData
        required property int index

        text: modelData
        font: control.font
        color: Math.abs(Tumbler.displacement) < 0.5 ? control.Material.foreground
                                                    : control.Material.secondaryTextColor
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        opacity: (control.enabled ? 1.0 : M3.disabledContentOpacity)
                 * (1.0 - Math.abs(Tumbler.displacement) / (control.visibleItemCount / 2))
        Behavior on color { ColorAnimation { duration: M3.short2 } }
    }

    // The rows are a path that turns when there are enough of them, and a
    // list that stops at its ends when there are not.
    // Each view says the room it wants and binds no size of its own: the
    // Loader would take that for the room wanted, and it sizes the view.
    contentItem: Component {
        Loader {
            sourceComponent: control.wrap ? turning : listed
        }
    }

    Component {
        id: turning
        PathView {
            implicitWidth: 60
            implicitHeight: 200
            model: control.model
            delegate: control.delegate
            currentIndex: control.currentIndex
            clip: true
            pathItemCount: control.visibleItemCount + 1
            preferredHighlightBegin: 0.5
            preferredHighlightEnd: 0.5
            highlightRangeMode: PathView.StrictlyEnforceRange
            flickDeceleration: control.flickDeceleration
            path: Path {
                startX: control.availableWidth / 2
                startY: -control.availableHeight / control.visibleItemCount / 2
                PathLine {
                    x: control.availableWidth / 2
                    y: control.availableHeight + control.availableHeight / control.visibleItemCount / 2
                }
            }
        }
    }

    Component {
        id: listed
        ListView {
            implicitWidth: 60
            implicitHeight: 200
            model: control.model
            delegate: control.delegate
            currentIndex: control.currentIndex
            clip: true
            orientation: ListView.Vertical
            boundsBehavior: Flickable.StopAtBounds
            // The template keeps the current row in the middle; the margins
            // let the first and the last come there.
            topMargin: (height - height / control.visibleItemCount) / 2
            bottomMargin: topMargin
            flickDeceleration: control.flickDeceleration
        }
    }
}
