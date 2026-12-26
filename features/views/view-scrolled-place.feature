# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html (cellWidth, cellHeight, snapMode, layoutDirection)
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html (snapMode)
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html (contentY)
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.ListView @api-QtQuick.GridView
Feature: Where a scrolled view is after its rows, its cells or its size change
  A view that snaps to its rows shows a row at its start after it laid them out anew too, and a view whose rows are replaced stays where it was.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 200
        property string cells
        property real gap: 10
        ListModel { id: rows }
        function fill(count) { for (let n = 0; n < count; n++) rows.append({ n }) }
        function refill(count) { rows.clear(); fill(count) }
        function refillLaidOut(count) { rows.clear(); list.forceLayout(); grid.forceLayout(); fill(count) }
        function insert(at) { rows.insert(at, { n: 100 }) }
        property int row
        function look(view) { row = (view === "list" ? list : grid).indexAt(1, 61) }
        function say() { cells = grid.cellWidth + " " + grid.cellHeight + " " + grid.contentHeight }
        component Row: Item { width: 30; height: 20 }
        ListView { id: list; objectName: "list"; width: 90; height: 100; model: rows; delegate: Row {} }
        GridView {
          id: grid; objectName: "grid"; x: 100; width: 90; height: 100
          cellWidth: 30; cellHeight: 20; model: rows; delegate: Row {}
        }
        Component.onCompleted: fill(60)
      }
      """
    When 50 milliseconds pass

  Rule: A cell has a size

    Scenario Outline: A cell <side> of <size> is not taken
      When the property "<side>" of "grid" is set to <size>
      And 50 milliseconds pass
      And the method "say" of "root" is called
      Then the property "cells" of "root" is "30 20 400"

      Examples:
        | side       | size |
        | cellWidth  | 0    |
        | cellWidth  | -5   |
        | cellHeight | 0    |
        | cellHeight | -5   |

    Scenario Outline: A cell <side> of <size> is <taken>
      When the property "<side>" of "grid" is set to <size>
      And 50 milliseconds pass
      Then the property "<side>" of "grid" is <taken>

      Examples:
        | side       | size | taken |
        | cellWidth  | 0.5  | 1     |
        | cellHeight | 0.5  | 1     |
        | cellWidth  | 1    | 1     |
        | cellWidth  | 30.4 | 30.4  |

    Scenario: A cell size that is refused does not end the binding that gave it
      When the property "cellWidth" of "grid" is bound to "parent.gap - 10"
      Then the property "cellWidth" of "grid" is 30
      When the property "gap" of "root" is set to 55
      Then the property "cellWidth" of "grid" is 45

  Rule: A view that snaps to its rows shows one at its start after a layout

    Scenario Outline: <view> <mode> goes to a row when its rows become <size> long
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "sized"
          width: 400; height: 200
          property real size: 20
          component Row: Item { width: 30; height: root.size }
          ListView {
            objectName: "sizedList"; width: 90; height: 100; model: 60; delegate: Row {}
            readonly property real into: ((contentY - originY) % root.size + root.size) % root.size
          }
          GridView {
            objectName: "sizedGrid"; x: 100; width: 90; height: 100
            cellWidth: 30; cellHeight: root.size; model: 60; delegate: Row {}
            readonly property real into: contentY % root.size
          }
        }
        """
      When the property "snapMode" of "<view>" is set to <mode>
      And the property "contentY" of "<view>" is set to <from>
      And 50 milliseconds pass
      And the property "size" of "sized" is set to <size>
      And 50 milliseconds pass
      Then the property "into" of "<view>" is <into>

      Examples: With a snap mode
        | view      | mode | from | size | into |
        | sizedList | 1    | 60   | 26   | 0    |
        | sizedList | 2    | 60   | 26   | 0    |
        | sizedGrid | 1    | 60   | 26   | 0    |
        | sizedGrid | 2    | 60   | 26   | 0    |

      Examples: Without one
        | view      | mode | from | size | into |
        | sizedGrid | 0    | 60   | 26   | 8    |

    Scenario Outline: A <view> at 71 goes to a row when <what> changes
      When the property "snapMode" of "<view>" is set to 1
      And the property "contentY" of "<view>" is set to 71
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is 71
      When the property "<what>" of "<view>" is set to <value>
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is <place>

      Examples:
        | view | what       | value | place |
        | list | height     | 80    | 80    |
        | grid | height     | 80    | 80    |
        | list | width      | 100   | 80    |
        | grid | width      | 100   | 80    |
        | list | topMargin  | 3     | 80    |
        | grid | topMargin  | 3     | 80    |
        | grid | cellWidth  | 45    | 80    |

    Scenario Outline: A <view> at 71 without a snap mode stays there when <what> changes
      When the property "contentY" of "<view>" is set to 71
      And 50 milliseconds pass
      And the property "<what>" of "<view>" is set to <value>
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is 71

      Examples:
        | view | what       | value |
        | list | height     | 80    |
        | grid | height     | 80    |
        | grid | cellWidth  | 45    |

    Scenario Outline: A <view> at 71 goes to a row when a row comes in at <at>
      When the property "snapMode" of "<view>" is set to 1
      And the property "contentY" of "<view>" is set to 71
      And 50 milliseconds pass
      And the method "insert" of "root" is called with <at>
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is 80

      Examples:
        | view | at |
        | grid | 12 |
        | grid | 50 |

    Scenario Outline: Halfway between two rows a <view> goes to the first
      When the property "snapMode" of "<view>" is set to 1
      And the property "contentY" of "<view>" is set to 70
      And 50 milliseconds pass
      And the property "height" of "<view>" is set to 80
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is 60

      Examples:
        | view |
        | list |
        | grid |

    Scenario Outline: The end of a <view> is a place to rest at
      When the property "snapMode" of "<view>" is set to 1
      And the property "height" of "<view>" is set to 90
      And 50 milliseconds pass
      And the property "contentY" of "<view>" is set to <end>
      And 50 milliseconds pass
      And the property "width" of "<view>" is set to 100
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is <end>

      Examples:
        | view | end  |
        | list | 1110 |
        | grid | 310  |

    Scenario: A list stays where it went to show its current row whole
      When the property "snapMode" of "list" is set to 1
      And the property "highlightMoveDuration" of "list" is set to 0
      And the property "height" of "list" is set to 90
      And 50 milliseconds pass
      And the property "currentIndex" of "list" is set to 10
      And 50 milliseconds pass
      Then the property "contentY" of "list" is 130
      When the property "width" of "list" is set to 100
      And 50 milliseconds pass
      Then the property "contentY" of "list" is 130

    # At the row before or after, the view would cut the current row, which the
    # keys then move from. Qt goes there, except in a list that has not been
    # scrolled since it went to its current row (the scenario before).
    @qt-diverges
    Scenario Outline: A <view> does not go to a row where that cuts its current one
      When the property "snapMode" of "<view>" is set to 1
      And the property "height" of "<view>" is set to 90
      And the property "currentIndex" of "<view>" is set to <current>
      And 500 milliseconds pass
      And the property "contentY" of "<view>" is set to <place>
      And 50 milliseconds pass
      And the property "width" of "<view>" is set to 100
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is <place>

      Examples:
        | view | current | place |
        | list | 10      | 130   |
        | grid | 27      | 110   |

  Rule: A view whose rows are replaced in one turn stays where it was

    Scenario: A grid at 60 is at the same cell of the new rows
      When the property "contentY" of "grid" is set to 60
      And 50 milliseconds pass
      And the method "refill" of "root" is called with 60
      And 50 milliseconds pass
      Then the property "contentY" of "grid" is 60
      And the property "originY" of "grid" is 0
      When the method "look" of "root" is called with "grid"
      Then the property "row" of "root" is 9

    # Qt keeps the 60 too, but moves the origin of the list to -920, so that
    # it shows row 49 or so where it showed row 3.
    @qt-diverges
    Scenario: A list at 60 is at the same row of the new rows
      When the property "contentY" of "list" is set to 60
      And 50 milliseconds pass
      And the method "refill" of "root" is called with 60
      And 50 milliseconds pass
      Then the property "contentY" of "list" is 60
      And the property "originY" of "list" is 0
      When the method "look" of "root" is called with "list"
      Then the property "row" of "root" is 3

    Scenario Outline: A <view> goes to the top when <method> leaves it <count> rows
      When the property "contentY" of "<view>" is set to 60
      And 50 milliseconds pass
      And the method "<method>" of "root" is called with <count>
      And 50 milliseconds pass
      Then the property "contentY" of "<view>" is 0

      Examples:
        | view | method        | count |
        | grid | refill        | 4     |
        | grid | refillLaidOut | 60    |
        | list | refillLaidOut | 60    |

  # A mirrored grid has the same rows in sight as before, so nothing calls
  # for another place. Qt goes to the top.
  @qt-diverges
  Scenario: A grid that runs the other way across stays where it was
    When the property "contentY" of "grid" is set to 60
    And 50 milliseconds pass
    And the property "layoutDirection" of "grid" is set to 1
    And 50 milliseconds pass
    Then the property "contentY" of "grid" is 60

  # The file says where the view starts, and in Qt too a Flickable starts
  # there. Qt's views are at 0 as soon as they are complete.
  @qt-diverges
  Scenario Outline: A <view> starts where its file says
    Given the QML:
      """qml
      import QtQuick
      <view> {
        objectName: "view"
        width: 90; height: 100
        contentY: 60
        model: 60
        delegate: Item { width: 30; height: 20 }
      }
      """
    When 50 milliseconds pass
    Then the property "contentY" of "view" is 60

    Examples:
      | view     |
      | ListView |
      | GridView |
