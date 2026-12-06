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
// scene's "Three" out 59.08 wide, but at 2x each segment is drawn 59.5 and
// the strip 178.5, starting on a device pixel (PR #942, round 5).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TabBar {
    id: control

    // The device pixels a segment snaps to: the screen's, and never coarser
    // than a 2x screen's. DECISION: Apple's look is measured only at 2x, so
    // a 1x render keeps the half points that line it up with Apple's 2x
    // pictures, as the reference kit compares them.
    readonly property real pixelRatio: Math.max(2, Screen.devicePixelRatio || 1)
    // The widest segment's own width, rounded up to whole device pixels;
    // the TabButtons take it while glass is on. Read from their implicit
    // widths, never their widths, so the two do not follow each other
    // round. The thousandth keeps a width already on a pixel from rounding
    // up a whole one through a float's last digit.
    readonly property real segmentWidth: {
        let widest = 0
        for (let i = 0; i < count; i++) {
            const tab = itemAt(i)
            if (tab)
                widest = Math.max(widest, tab.implicitWidth)
        }
        return Math.ceil(widest * pixelRatio - 0.001) / pixelRatio
    }
    readonly property real segmentsWidth: count * segmentWidth + Math.max(0, count - 1) * spacing
    // What a bar wider than its segments leaves before them, to the
    // nearest device pixel, so the strip starts on one; the rest is after
    // them (`endSide`).
    readonly property real side: MacOSTheme.glass
                                 ? Math.max(0, Math.round((width - segmentsWidth) / 2 * pixelRatio) / pixelRatio)
                                 : 0
    readonly property real endSide: MacOSTheme.glass ? Math.max(0, width - segmentsWidth - side) : 0

    implicitWidth: MacOSTheme.glass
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
    leftInset: side
    rightInset: endSide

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
            implicitHeight: MacOSTheme.metrics.segmentHeight
            radius: MacOSTheme.boxRadius
            // With Liquid Glass on, a plain fill with no edge (Aqua.glassWell,
            // measured on macOS 27).
            color: MacOSTheme.glass ? Aqua.glassWell(MacOSTheme.dark) : MacOSTheme.well
            border.width: MacOSTheme.glass ? 0 : 0.5
            border.color: MacOSTheme.fieldStroke
            opacity: control.enabled ? 1 : 0.5
        }
    }
}
