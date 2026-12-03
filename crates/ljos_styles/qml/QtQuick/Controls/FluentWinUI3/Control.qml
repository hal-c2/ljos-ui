// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: Qt's Control
// page (https://doc.qt.io/qt-6/qml-qtquick-controls-control.html) and the
// style's page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html).
// A bare control draws nothing of its own, so it is Basic's: only its
// implicit size, from its background, content and paddings.
import QtQuick
import QtQuick.Templates as T

T.Control {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)
}
