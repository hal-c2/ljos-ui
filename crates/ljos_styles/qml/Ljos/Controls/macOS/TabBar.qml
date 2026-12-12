// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS tab bar, the API
// of Ljos.Controls' TabBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Segmented controls", "Tab views").
//
// DECISION: a segmented control: a `well` strip of radius 5 and the
// segment height, holding TabButtons that draw `Segment`s; the selected
// one is raised. Tabs are as wide as their text, from the start, and a row
// that does not fit scrolls as Ljos.Controls' does.
//
// With Liquid Glass on, as macOS 27 draws SwiftUI's segmented Picker (PR
// #942's pictures): every segment is as wide as the widest one asks
// (`segmentWidth`), and the strip keeps to its segments' width, in the
// middle of a bar that is wider: its insets and padding take up the rest.
// macOS draws each segment on whole device pixels: SwiftUI lays the
// scene's "Three" out 59.08 wide, but at 2x each segment is drawn 59.5
// (PR #942, round 5). The strip behind them is not the rounded segments'
// 178.5: it is the segments as laid out, 177.23, rounded up to 177.5 and
// started on the device pixel nearest where they start, 71.5–249 in a
// 260 frame at 30 (round 6), while the selected segment stays where the
// rounded segments put it. A segment's plate is inset a point, more than
// the strip falls short of the rounded segments at either end.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.TabBar {
    id: control

    // The device pixels a segment snaps to: the screen's. An off-screen
    // picture that stands for another screen (the reference kit's 1x render
    // of Apple's 2x pictures) sets it; on a 1x screen half points would
    // land between pixels, so it is never forced up.
    property real pixelRatio: Screen.devicePixelRatio || 1
    // The widest segment's own width, rounded up to whole device pixels;
    // the TabButtons take it while glass is on. Read from their implicit
    // widths, never their widths, so the two do not follow each other
    // round. The thousandth keeps a width already on a pixel from rounding
    // up a whole one through a float's last digit.
    readonly property real widestSegment: {
        let widest = 0
        for (let i = 0; i < count; i++) {
            const tab = itemAt(i)
            if (tab)
                widest = Math.max(widest, tab.implicitWidth)
        }
        return widest
    }
    readonly property real segmentWidth: Math.ceil(widestSegment * pixelRatio - 0.001) / pixelRatio
    readonly property real segmentsWidth: count * segmentWidth + Math.max(0, count - 1) * spacing
    // The segments as laid out before rounding, and the strip behind them:
    // that width rounded up to device pixels, from the device pixel
    // nearest where those segments would start in the middle of the bar.
    readonly property real laidOutWidth: count * widestSegment + Math.max(0, count - 1) * spacing
    readonly property real stripWidth: Math.ceil(laidOutWidth * pixelRatio - 0.001) / pixelRatio
    readonly property real stripSide: control.MacOSLook.scheme.glass
                                      ? Math.max(0, Math.round((width - laidOutWidth) / 2 * pixelRatio) / pixelRatio)
                                      : 0
    // What a bar wider than its segments leaves before them, to the
    // nearest device pixel, so the strip starts on one; the rest is after
    // them (`endSide`).
    readonly property real side: control.MacOSLook.scheme.glass
                                 ? Math.max(0, Math.round((width - segmentsWidth) / 2 * pixelRatio) / pixelRatio)
                                 : 0
    readonly property real endSide: control.MacOSLook.scheme.glass ? Math.max(0, width - segmentsWidth - side) : 0

    implicitWidth: control.MacOSLook.scheme.glass
                   ? segmentsWidth
                   : Math.max(implicitBackgroundWidth + leftInset + rightInset,
                              contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    clip: true
    spacing: 0
    padding: 0
    leftPadding: side
    rightPadding: endSide
    leftInset: stripSide
    rightInset: control.MacOSLook.scheme.glass ? Math.max(0, width - stripSide - stripWidth) : 0

    contentItem: Component {
        ListView {
            model: control.contentModel
            currentIndex: control.currentIndex

            spacing: control.spacing
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.AutoFlickIfNeeded
            snapMode: ListView.SnapToItem

            highlightMoveDuration: 0
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: 40
            preferredHighlightEnd: width - 40
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: control.MacOSLook.scheme.metrics.segmentHeight
            radius: control.MacOSLook.scheme.boxRadius
            // With Liquid Glass on, a plain fill with no edge (Aqua.glassWell,
            // measured on macOS 27).
            color: control.MacOSLook.scheme.glass ? Aqua.glassWell(control.MacOSLook.scheme.dark) : control.MacOSLook.scheme.well
            border.width: control.MacOSLook.scheme.glass ? 0 : 0.5
            border.color: control.MacOSLook.scheme.fieldStroke
            opacity: control.enabled ? 1 : 0.5
        }
    }
}
