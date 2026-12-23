# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#positionViewAtIndex-method
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#section-properties-and-signals
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: What a view shows with the row it is brought to
  A view that goes to its current row brings the header along with the first row and the footer
  with the last one, margins included, and the section heading with the row below it. A row that is
  longer than the view is shown from its start.

  Rule: The first and the last row come with what is beyond them

    Scenario Outline: A view with <what> that goes to its <row> row shows them too
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          Component { id: bar; Rectangle { width: 30; height: 30 } }
          Component { id: tall; Rectangle { width: 30; height: 90 } }
          <type> {
            id: view; objectName: "view"; width: 80; height: 100; highlightMoveDuration: 0
            <with>
            delegate: Rectangle { width: 40; height: 40 }
          }
          function go(from, to) { view.currentIndex = from; view.currentIndex = to }
        }
        """
      When 50 milliseconds pass
      And the method "go" of "root" is called with <moves>
      And 50 milliseconds pass
      Then the property "contentY" of "view" is <at>

      Examples:
        | what            | row    | type     | moves | with                                                                  | at   |
        | a header        | first  | ListView | 6, 0  | model: 12; header: bar                                                | -30  |
        | a header        | second | ListView | 6, 1  | model: 12; header: bar                                                | 40   |
        | a footer        | last   | ListView | 6, 11 | model: 12; footer: bar                                                | 410  |
        | margins         | first  | ListView | 6, 0  | model: 12; topMargin: 25; bottomMargin: 15                            | -25  |
        | margins         | last   | ListView | 6, 11 | model: 12; topMargin: 25; bottomMargin: 15                            | 395  |
        | a tall header   | first  | ListView | 6, 0  | model: 12; header: tall                                               | -90  |
        | a tall footer   | last   | ListView | 6, 11 | model: 12; footer: tall                                               | 470  |
        | rows upwards    | first  | ListView | 6, 0  | model: 12; header: bar; verticalLayoutDirection: ListView.BottomToTop | -70  |
        | rows upwards    | last   | ListView | 6, 11 | model: 12; footer: bar; verticalLayoutDirection: ListView.BottomToTop | -510 |
        | cells, a header | first  | GridView | 15, 1 | model: 24; cellWidth: 40; cellHeight: 40; header: bar                 | -30  |
        | cells, a footer | last   | GridView | 1, 22 | model: 24; cellWidth: 40; cellHeight: 40; footer: bar                 | 410  |

  Rule: A row longer than the view is shown from its start

    Scenario Outline: The view goes to a long row from <where>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          // Where a view starts that has come past rows it never made is an estimate.
          property real above: view.contentY - view.currentItem.y
          ListView {
            id: view; width: 80; height: 100; model: 12
            highlightMoveDuration: 0; highlightResizeDuration: 0
            delegate: Rectangle { required property int index; width: 40; height: index === 5 ? 250 : 40 }
          }
          function start(from) { view.currentIndex = from }
          function go() { view.currentIndex = 5 }
        }
        """
      When 50 milliseconds pass
      And the method "start" of "root" is called with <from>
      And 50 milliseconds pass
      And the method "go" of "root" is called
      And 50 milliseconds pass
      Then the property "above" of "root" is 0

      Examples:
        | where       | from |
        | above it    | 0    |
        | right below | 6    |
        | far below   | 11   |

  Rule: A row comes with the section heading before it

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 100
          property int row: 0
          ListView {
            id: view; objectName: "view"; width: 80; height: root.room; highlightMoveDuration: 0
            currentIndex: root.row; cacheBuffer: 1000
            model: ListModel { Component.onCompleted: { for (const k of "aaabbbcccc") append({ k: k }) } }
            section.property: "k"; section.delegate: Rectangle { width: 40; height: 20 }
            delegate: Rectangle { width: 40; height: 40 }
          }
          function put(y) { view.contentY = y }
          function to(row, mode) {
            const modes = {
              Beginning: ListView.Beginning, Center: ListView.Center, End: ListView.End,
              Visible: ListView.Visible, Contain: ListView.Contain
            }
            view.positionViewAtIndex(row, modes[mode])
          }
        }
        """
      When 50 milliseconds pass

    Scenario Outline: The view at <from> goes to the current row <row>
      When the method "put" of "root" is called with <from>
      And the property "row" of "root" is set to <row>
      And 50 milliseconds pass
      Then the property "contentY" of "view" is <at>

      Examples:
        | from | row | at  |
        | 360  | 3   | 140 |
        | 360  | 4   | 200 |
        | 150  | 3   | 140 |
        | 0    | 3   | 100 |
        | 0    | 9   | 360 |

    Scenario Outline: A list that gets its height late starts with the heading of row <row>
      When the property "room" of "root" is set to 0
      And the property "row" of "root" is set to <row>
      And 50 milliseconds pass
      And the property "room" of "root" is set to 100
      And 50 milliseconds pass
      Then the property "contentY" of "view" is <at>

      Examples:
        | row | at  |
        | 3   | 140 |
        | 4   | 200 |

    Scenario Outline: A list at <from> that is brought to row <row> by <mode> counts the heading in
      When the method "put" of "root" is called with <from>
      And the method "to" of "root" is called with <row>, "<mode>"
      Then the property "contentY" of "view" is <at>

      Examples:
        | from | row | mode      | at  |
        | 0    | 3   | Beginning | 140 |
        | 0    | 3   | Center    | 120 |
        | 0    | 3   | End       | 100 |
        | 360  | 3   | Visible   | 140 |
        | 170  | 3   | Visible   | 170 |
        | 170  | 3   | Contain   | 140 |
        | 0    | 4   | Beginning | 200 |

  Rule: A row that only touches the view

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          ListView {
            id: view; objectName: "view"; width: 80; height: 80; model: 12
            delegate: Rectangle { width: 40; height: 40 }
          }
          function to(y, row, mode) { view.contentY = y; view.positionViewAtIndex(row, mode) }
        }
        """
      When 50 milliseconds pass

    Scenario Outline: The row <where> is <seen>
      When the method "to" of "root" is called with <from>, <row>, <mode>
      Then the property "contentY" of "view" is <at>

      # 3 is ListView.Visible and 4 ListView.Contain.
      Examples:
        | where                           | seen                                | from | row | mode | at  |
        | that starts where the view ends | left there when asked to be visible | 0    | 2   | 3    | 0   |
        | that starts where the view ends | brought in to be held               | 0    | 2   | 4    | 40  |
        | that ends where the view starts | brought in to be visible            | 200  | 4   | 3    | 160 |
