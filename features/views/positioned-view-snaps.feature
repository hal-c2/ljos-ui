# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#positionViewAtIndex-method
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#snapMode-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#snapMode-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#preferredHighlightBegin-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A view that snaps stands at the start of a row when a script brings it to one
  With a `snapMode`, `positionViewAtIndex` puts the row where it is asked to and then the view
  at the nearest start of a row, so that it never stands between two. Halfway between two rows
  it is the first of them. The start of a header and the end of the content are such places
  too, and a row that is where it was asked for moves nothing.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 400; height: 100
        property string seen
        component Row: Item { width: 20; height: 20 }
        ListView { id: list; width: 50; height: 50; model: 23; delegate: Row {} }
        ListView { id: across; width: 50; height: 50; model: 23; orientation: Qt.Horizontal; delegate: Row {} }
        ListView { id: headed; width: 50; height: 50; model: 23; delegate: Row {}
          header: Item { width: 9; height: 33 } footer: Item { width: 9; height: 27 } }
        GridView { id: grid; width: 60; height: 50; cellWidth: 30; cellHeight: 20; model: 45; delegate: Row {} }
        ListView { id: up; width: 50; height: 50; model: 23; verticalLayoutDirection: ListView.BottomToTop; delegate: Row {} }
        ListView { id: ranged; width: 50; height: 50; model: 23; delegate: Row {}
          highlightRangeMode: ListView.ApplyRange; preferredHighlightBegin: 15; preferredHighlightEnd: 35 }
        function bring(view, snap, row) {
          view.snapMode = snap
          const at = [ListView.Beginning, ListView.Center, ListView.End, ListView.Visible, ListView.Contain, ListView.SnapPosition].map(mode => {
            view.positionViewAtBeginning()
            view.positionViewAtIndex(row, mode)
            return view === across ? view.contentX : view.contentY
          })
          seen = at.join(" ")
        }
        function look(name, snap, row) { bring({ list, across, headed, grid, up, ranged }[name], snap, row) }
      }
      """

  # Where the view is for Beginning, Center, End, Visible, Contain and SnapPosition.
  Scenario Outline: The view "<view>" with snapMode <snap> is brought to row <row>
    When the method "look" of "root" is called with "<view>", <snap>, <row>
    Then the property "seen" of "root" is "<places>"

    Examples:
      | view   | snap | row | places                        |
      | list   | 0    | 10  | 200 185 170 170 170 200       |
      | list   | 1    | 10  | 200 180 160 160 160 200       |
      | list   | 2    | 10  | 200 180 160 160 160 200       |
      | list   | 1    | 0   | 0 0 0 0 0 0                   |
      | list   | 1    | 21  | 410 400 380 380 380 410       |
      | list   | 1    | 22  | 410 410 410 410 410 410       |
      | across | 1    | 10  | 200 180 160 160 160 200       |
      | across | 2    | 21  | 410 400 380 380 380 410       |
      | headed | 0    | 0   | 0 -15 -30 -33 -30 0           |
      | headed | 1    | 0   | 0 0 -33 -33 -33 0             |
      | headed | 1    | 10  | 200 180 160 160 160 200       |
      | headed | 1    | 21  | 420 400 380 380 380 420       |
      | headed | 1    | 22  | 437 420 400 400 400 437       |
      | grid   | 0    | 21  | 200 185 170 170 170 200       |
      | grid   | 1    | 21  | 200 180 160 160 160 200       |
      | grid   | 2    | 21  | 200 180 160 160 160 200       |
      | grid   | 1    | 44  | 410 410 410 410 410 410       |
      | up     | 0    | 10  | -250 -235 -220 -220 -220 -250 |
      | up     | 1    | 10  | -250 -230 -210 -210 -210 -250 |
      | ranged | 0    | 10  | 200 185 170 170 170 185       |
      | ranged | 1    | 10  | 205 185 165 165 165 185       |
      | ranged | 2    | 10  | 205 185 165 165 165 185       |

  # Qt goes back to the start of the row before, and never shows the last row whole.
  @qt-diverges
  Scenario: A view that runs upwards shows its last row whole at its end
    When the method "look" of "root" is called with "up", 1, 22
    Then the property "seen" of "root" is "-460 -460 -460 -460 -460 -460"
