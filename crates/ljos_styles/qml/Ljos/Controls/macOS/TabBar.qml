// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS tab bar, the API
// of Ljos.Controls' TabBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Segmented controls", "Tab views").
//
// DECISION: a segmented control: a `well` strip of radius 5 and the
// segment height, holding TabButtons that draw `Segment`s; the selected
// one is raised. Tabs are as wide as their text, from the start, and a row
// that does not fit scrolls as Ljos.Controls' does.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    clip: true
    spacing: 0
    padding: 0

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
