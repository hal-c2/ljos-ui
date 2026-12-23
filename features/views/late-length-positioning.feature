# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#positionViewAtIndex-method
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#positionViewAtBeginning-method
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#positionViewAtIndex-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A view is brought to a row before it has a length
  `positionViewAtIndex` and its like are often called while a page is built, when the view has no
  height yet. The view then goes where a view of no length has to go, and keeps that place when
  its length comes, unless that leaves room after the last row.

  # Where the view is at each of the lengths 0, 100, 0, 100, 60 and 160.
  Scenario Outline: A list <how> brought to <where> keeps that place
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real room: 0
        property var rooms: [100, 0, 100, 60, 160]
        property string seen: ""
        ListView {
          id: view; width: 50; height: root.room; model: 12; currentIndex: -1
          <with>
          delegate: Rectangle { width: 40; height: 40 }
          Component.onCompleted: <call>
        }
        Component { id: bar; Rectangle { width: 30; height: 30 } }
        Timer {
          interval: 50; running: true; repeat: true
          onTriggered: {
            root.seen += (root.seen && " ") + view.contentY
            if (root.rooms.length) root.room = root.rooms.shift()
            else running = false
          }
        }
      }
      """
    When 400 milliseconds pass
    Then the property "seen" of "root" is "<places>"

    Examples:
      | how                      | where                   | call                                          | with                                          | places                        |
      | downwards                | the start of a row      | positionViewAtIndex(5, ListView.Beginning)    |                                               | 200 200 200 200 200 200       |
      | downwards                | the middle of a row     | positionViewAtIndex(5, ListView.Center)       |                                               | 220 220 220 220 220 220       |
      | downwards                | the end of a row        | positionViewAtIndex(5, ListView.End)          |                                               | 240 240 240 240 240 240       |
      | downwards                | see the first row       | positionViewAtIndex(0, ListView.Visible)      |                                               | 0 0 0 0 0 0                   |
      | downwards                | see a row               | positionViewAtIndex(5, ListView.Visible)      |                                               | 240 240 240 240 240 240       |
      | downwards                | hold a row              | positionViewAtIndex(5, ListView.Contain)      |                                               | 200 200 200 200 200 200       |
      | downwards                | where it snaps to a row | positionViewAtIndex(5, ListView.SnapPosition) | snapMode: ListView.SnapToItem                 | 200 200 200 200 200 200       |
      | downwards                | its end                 | positionViewAtEnd()                           |                                               | 480 380 380 380 380 320       |
      | with a header and footer | its end                 | positionViewAtEnd()                           | header: bar; footer: bar                      | 510 410 410 410 410 350       |
      | with a header and footer | its beginning           | positionViewAtBeginning()                     | header: bar; footer: bar                      | -30 -30 -30 -30 -30 -30       |
      | upwards                  | the start of a row      | positionViewAtIndex(5, ListView.Beginning)    | verticalLayoutDirection: ListView.BottomToTop | -200 -300 -200 -300 -260 -360 |
      | upwards                  | the end of a row        | positionViewAtIndex(5, ListView.End)          | verticalLayoutDirection: ListView.BottomToTop | -240 -340 -240 -340 -300 -400 |
      | upwards                  | its end                 | positionViewAtEnd()                           | verticalLayoutDirection: ListView.BottomToTop | -480 -480 -380 -480 -440 -480 |

  # Such rows have no length until the scene lays their text out. What is seen is the row at the
  # top of the view at each length, and how many tenths of it are above.
  Scenario Outline: A list of rows as long as their text, brought to <where>, shows it at every length
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real room: 0
        property var rooms: [100, 0, 100, 60, 160]
        property string seen: ""
        ListView {
          id: view; width: 50; height: root.room; model: 40; <with>
          delegate: <rows>
        }
        Timer {
          interval: 50; running: true; repeat: true
          onTriggered: {
            const row = view.itemAt(1, view.contentY + 1)
            const above = row ? Math.round((view.contentY - row.y) / row.height * 10) : ""
            root.seen += (root.seen && " ") + (row ? row.index : "none") + ":" + above
            if (root.rooms.length) root.room = root.rooms.shift()
            else running = false
          }
        }
      }
      """
    When 400 milliseconds pass
    Then the property "seen" of "root" is "<places>"

    Examples:
      | where                      | rows                                                                                                       | with                                                                                | places                  |
      | its current row            | Text { required property int index; text: "row"; width: 40 }                                               | currentIndex: 5                                                                     | 5:0 5:0 5:0 5:0 5:0 5:0 |
      | its current row in an item | Item { required property int index; width: 40; height: t.implicitHeight + 8; Text { id: t; text: "row" } } | currentIndex: 5                                                                     | 5:0 5:0 5:0 5:0 5:0 5:0 |
      | the start of a row         | Text { required property int index; text: "row"; width: 40 }                                               | currentIndex: -1; Component.onCompleted: positionViewAtIndex(5, ListView.Beginning) | 5:0 5:0 5:0 5:0 5:0 5:0 |
      | the start of a row's item  | Item { required property int index; width: 40; height: t.implicitHeight + 8; Text { id: t; text: "row" } } | currentIndex: -1; Component.onCompleted: positionViewAtIndex(5, ListView.Beginning) | 5:0 5:0 5:0 5:0 5:0 5:0 |
      | the middle of a row        | Text { required property int index; text: "row"; width: 40 }                                               | currentIndex: -1; Component.onCompleted: positionViewAtIndex(5, ListView.Center)    | 5:5 5:5 5:5 5:5 5:5 5:5 |
      | the middle of a row's item | Item { required property int index; width: 40; height: t.implicitHeight + 8; Text { id: t; text: "row" } } | currentIndex: -1; Component.onCompleted: positionViewAtIndex(5, ListView.Center)    | 5:5 5:5 5:5 5:5 5:5 5:5 |

  Scenario Outline: A grid brought to <where> keeps that place
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real room: 0
        property var rooms: [100, 0, 100, 60, 160]
        property string seen: ""
        GridView {
          id: view; width: 80; height: root.room; cellWidth: 40; cellHeight: 40; model: 24; currentIndex: -1
          delegate: Rectangle { width: 30; height: 30 }
          Component.onCompleted: <call>
        }
        Timer {
          interval: 50; running: true; repeat: true
          onTriggered: {
            root.seen += (root.seen && " ") + view.contentY
            if (root.rooms.length) root.room = root.rooms.shift()
            else running = false
          }
        }
      }
      """
    When 400 milliseconds pass
    Then the property "seen" of "root" is "<places>"

    Examples:
      | where               | call                                        | places                  |
      | the start of a cell | positionViewAtIndex(11, GridView.Beginning) | 200 200 200 200 200 200 |
      | the middle of one   | positionViewAtIndex(11, GridView.Center)    | 220 220 220 220 220 220 |
      | the end of one      | positionViewAtIndex(11, GridView.End)       | 240 240 240 240 240 240 |
      | hold a cell         | positionViewAtIndex(11, GridView.Contain)   | 200 200 200 200 200 200 |
      | its end             | positionViewAtEnd()                         | 480 380 380 380 380 320 |

  Scenario Outline: A list that lost its length and was sent <where> shows that when it is back
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real room: 100
        property string seen: ""
        ListView {
          id: view; width: 50; height: root.room; model: 12; highlightMoveDuration: 0
          delegate: Rectangle { width: 40; height: 40 }
        }
        Timer { interval: 50; running: true; onTriggered: { view.contentY = 100; root.room = 0 } }
        Timer { interval: 100; running: true; onTriggered: <code> }
        Timer { interval: 150; running: true; onTriggered: { root.seen = view.contentY; root.room = 100 } }
        Timer { interval: 200; running: true; onTriggered: root.seen += " " + view.contentY }
      }
      """
    When 250 milliseconds pass
    Then the property "seen" of "root" is "<places>"

    Examples:
      | where            | code                                            | places  |
      | nowhere          | {}                                              | 100 100 |
      | to a current row | view.currentIndex = 6                           | 240 240 |
      | to a row         | view.positionViewAtIndex(6, ListView.Beginning) | 240 240 |
