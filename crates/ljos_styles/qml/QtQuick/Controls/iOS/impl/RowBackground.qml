// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Lists and
// tables"): a row of an inset grouped list. It is the secondary grouped
// background, greyer while held down, the tint's faint wash when
// highlighted, with a hairline separator under it that starts where the
// text does. A row first or last in its section (`first`, `last`) is
// rounded on that side; one alone is rounded all round.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: row

    property bool down: false
    property bool highlighted: false
    property bool first: false
    property bool last: false
    // Where the separator starts, from the start edge: under the text.
    property real separatorInset: IOSStyle.rowInset
    property bool showSeparator: !last
    property bool mirrored: false
    property real cornerRadius: IOSStyle.groupRadius
    property color fill: IOSStyle.secondarySystemGroupedBackground

    implicitWidth: 200
    implicitHeight: IOSStyle.rowHeight

    // Rounded where the section starts or ends: a rounded plate, and a
    // square one over the side that goes on to the next row.
    Rectangle {
        id: plate
        width: parent.width
        height: parent.height
        radius: row.first || row.last ? row.cornerRadius : 0
        color: row.down ? IOSStyle.systemGray5 : row.highlighted ? IOSStyle.alpha(IOSStyle.tint, 0.15) : row.fill
    }
    Rectangle {
        visible: plate.radius > 0 && !(row.first && row.last)
        y: row.first ? row.height / 2 : 0
        width: parent.width
        height: row.height / 2
        color: plate.color
    }

    Rectangle {
        visible: row.showSeparator
        x: row.mirrored ? 0 : row.separatorInset
        y: row.height - height
        width: row.width - row.separatorInset
        height: 0.5
        color: IOSStyle.separator
    }
}
