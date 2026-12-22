# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#highlightFollowsCurrentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-gridview.html#currentIndex-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A view that gets its length late shows its current row
  A view is often laid out, filled and told its current row before its own height or width
  arrives. Without a length it shows nothing, and it is put where the current row starts, so that
  the row is what shows when the length comes. The same holds when the length goes to 0 and
  comes back.

  Rule: A list without a length is where its current row starts

    # Where the view is at each of the lengths 0, 100, 0, 100, 60 and 160.
    Scenario Outline: The current row <row> of a list <how> is in sight at every length
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property var rooms: [100, 0, 100, 60, 160]
          property string seen: ""
          Component { id: bar; Rectangle { width: 30; height: 30 } }
          ListView {
            id: view; model: 12; currentIndex: <row>
            <size>
            delegate: Rectangle { width: 40; height: 40 }
          }
          Timer {
            interval: 50; running: true; repeat: true
            onTriggered: {
              root.seen += (root.seen && " ") + (view.contentX + view.contentY)
              if (root.rooms.length) root.room = root.rooms.shift()
              else running = false
            }
          }
        }
        """
      When 400 milliseconds pass
      Then the property "seen" of "root" is "<places>"

      Examples:
        | how            | row | size                                                                                            | places                        |
        | downwards      | 0   | width: 50; height: root.room                                                                    | 0 0 0 0 0 0                   |
        | downwards      | 1   | width: 50; height: root.room                                                                    | 40 40 40 40 40 40             |
        | downwards      | 5   | width: 50; height: root.room                                                                    | 200 200 200 200 200 200       |
        | downwards      | 11  | width: 50; height: root.room                                                                    | 440 380 380 380 380 320       |
        | to the right   | 5   | height: 50; width: root.room; orientation: ListView.Horizontal                                  | 200 200 200 200 200 200       |
        | to the right   | 11  | height: 50; width: root.room; orientation: ListView.Horizontal                                  | 440 380 380 380 380 320       |
        | upwards        | 0   | width: 50; height: root.room; verticalLayoutDirection: ListView.BottomToTop                     | 0 -100 0 -100 -60 -160        |
        | upwards        | 5   | width: 50; height: root.room; verticalLayoutDirection: ListView.BottomToTop                     | -200 -300 -200 -300 -260 -360 |
        | upwards        | 11  | width: 50; height: root.room; verticalLayoutDirection: ListView.BottomToTop                     | -440 -480 -380 -480 -440 -480 |
        | to the left    | 5   | height: 50; width: root.room; orientation: ListView.Horizontal; layoutDirection: Qt.RightToLeft | -200 -300 -200 -300 -260 -360 |
        | with a header  | 0   | width: 50; height: root.room; header: bar                                                       | -30 -30 -30 -30 -30 -30       |
        | with a header  | 5   | width: 50; height: root.room; header: bar                                                       | 200 200 200 200 200 200       |
        | with a footer  | 11  | width: 50; height: root.room; footer: bar                                                       | 470 410 410 410 410 350       |
        | with margins   | 0   | width: 50; height: root.room; topMargin: 25; bottomMargin: 15                                   | -25 -25 -25 -25 -25 -25       |
        | with margins   | 11  | width: 50; height: root.room; topMargin: 25; bottomMargin: 15                                   | 455 395 395 395 395 335       |
        | that snaps     | 5   | width: 50; height: root.room; snapMode: ListView.SnapToItem                                     | 200 200 200 200 200 200       |
        | that shows one | 5   | width: 50; height: root.room; snapMode: ListView.SnapOneItem                                    | 200 200 200 200 200 200       |

    Scenario Outline: A list whose current row is <what> is where that row starts
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property string seen: ""
          ListView {
            id: view; width: 50; height: root.room; highlightMoveDuration: 0
            delegate: Rectangle { width: 40; height: 40 }
            <code>
          }
          Timer { interval: 100; running: true; onTriggered: { root.seen = view.contentY; root.room = 100 } }
          Timer { interval: 150; running: true; onTriggered: root.seen += " " + view.contentY }
        }
        """
      When 200 milliseconds pass
      Then the property "seen" of "root" is "<places>"

      Examples:
        | what                                | code                                                                                 | places  |
        | said when it is complete            | model: 12; Component.onCompleted: currentIndex = 5                                   | 200 200 |
        | the first, said when it is complete | model: 12; Component.onCompleted: currentIndex = 0                                   | 0 0     |
        | said later                          | model: 12; Timer { interval: 50; running: true; onTriggered: view.currentIndex = 5 } | 200 200 |
        | said, and then the first one again  | model: 12; Component.onCompleted: { currentIndex = 7; currentIndex = 0 }             | 0 0     |
        | moved to with a method              | model: 12; Component.onCompleted: incrementCurrentIndex()                            | 40 40   |
        | said right after its rows came      | Component.onCompleted: { model = 12; currentIndex = 5 }                              | 200 200 |

    Scenario: The first row stays in sight when rows of their own height come before the list's
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var items: []
          property real room: 0
          property string seen: ""
          Component.onCompleted: { items = Array.from({ length: 12 }, (_, i) => i); later.start() }
          Timer { id: later; interval: 1; onTriggered: { root.seen = view.contentY; root.room = 300 } }
          Timer { interval: 50; running: true; onTriggered: root.seen += " " + view.contentY }
          ListView {
            id: view; width: 300; height: root.room; model: root.items
            currentIndex: root.items.length > 0 ? 0 : -1
            delegate: Column {
              required property int index
              width: ListView.view.width
              Rectangle { visible: parent.index % 3 === 0; width: 40; height: 24 }
              Rectangle { width: parent.width; height: 40 }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "seen" of "root" is "0 0"

    @ljos-only
    Scenario: The first row stays in sight in a file lowered to Ljós's API
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property var items: []
          property real room: 0
          property string seen: ""
          Component.onCompleted: { items = Array.from({ length: 12 }, (_, i) => i); later.start() }
          Timer { id: later; interval: 1; onTriggered: { root.seen = view.contentY; root.room = 300 } }
          Timer { interval: 50; running: true; onTriggered: root.seen += " " + view.contentY }
          ListView {
            id: view; width: 300; height: root.room; model: root.items
            currentIndex: root.items.length > 0 ? 0 : -1
            delegate: Column {
              required property int index
              width: ListView.view.width
              Rectangle { visible: parent.index % 3 === 0; width: 40; height: 24 }
              Rectangle { width: parent.width; height: 40 }
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "seen" of "root" is "0 0"

  Rule: What else moves the view before it has a length has the last word

    Scenario Outline: A list <moved> stays there when its length comes
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property string seen: ""
          ListView {
            id: view; width: 50; height: root.room; model: 12; currentIndex: 7
            delegate: Rectangle { width: 40; height: 40 }
          }
          Timer { interval: 50; running: true; onTriggered: <code> }
          Timer { interval: 100; running: true; onTriggered: { root.seen = view.contentY; root.room = 100 } }
          Timer { interval: 150; running: true; onTriggered: root.seen += " " + view.contentY }
        }
        """
      When 200 milliseconds pass
      Then the property "seen" of "root" is "<places>"

      Examples:
        | moved                  | code                                            | places  |
        | put at a place         | view.contentY = 100                             | 100 100 |
        | put at its beginning   | view.contentY = 0                               | 0 0     |
        | brought to another row | view.positionViewAtIndex(2, ListView.Beginning) | 80 80   |

  Rule: A grid without a length is where the line of its current cell starts

    # Where the view is at each of the lengths 0, 100, 0, 100, 60 and 160.
    Scenario Outline: The current cell <cell> of a grid <how> is in sight at every length
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property var rooms: [100, 0, 100, 60, 160]
          property string seen: ""
          Component { id: bar; Rectangle { width: 30; height: 30 } }
          GridView {
            id: view; model: 24; currentIndex: <cell>; cellWidth: 40; cellHeight: 40
            <size>
            delegate: Rectangle { width: 30; height: 30 }
          }
          Timer {
            interval: 50; running: true; repeat: true
            onTriggered: {
              root.seen += (root.seen && " ") + (view.contentX + view.contentY)
              if (root.rooms.length) root.room = root.rooms.shift()
              else running = false
            }
          }
        }
        """
      When 400 milliseconds pass
      Then the property "seen" of "root" is "<places>"

      Examples:
        | how           | cell | size                                                         | places                  |
        | downwards     | 1    | width: 80; height: root.room                                 | 0 0 0 0 0 0             |
        | downwards     | 11   | width: 80; height: root.room                                 | 200 200 200 200 200 200 |
        | downwards     | 23   | width: 80; height: root.room                                 | 440 380 380 380 380 320 |
        | to the right  | 11   | height: 80; width: root.room; flow: GridView.FlowTopToBottom | 200 200 200 200 200 200 |
        | with a header | 0    | width: 80; height: root.room; header: bar                    | -30 -30 -30 -30 -30 -30 |
        | with a footer | 23   | width: 80; height: root.room; footer: bar                    | 470 410 410 410 410 350 |

    # Qt takes a grid that runs upwards back to its beginning once its length changes, with the
    # current cell out of sight. Ljós keeps what is shown, as both do for a list.
    @qt-diverges
    Scenario: The current cell of a grid upwards stays in sight
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property var rooms: [100, 0, 100]
          property string seen: ""
          GridView {
            id: view; width: 80; height: root.room; model: 24; currentIndex: 11
            cellWidth: 40; cellHeight: 40; verticalLayoutDirection: GridView.BottomToTop
            delegate: Rectangle { width: 30; height: 30 }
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
      When 300 milliseconds pass
      Then the property "seen" of "root" is "-200 -300 -200 -300"

  Rule: The other side may come late too

    Scenario: A list that gets its width late keeps its current row in sight
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property string seen: ""
          ListView {
            id: view; width: root.room; height: 100; model: 12; currentIndex: 7
            delegate: Rectangle { width: 40; height: 40 }
          }
          Timer { interval: 50; running: true; onTriggered: { root.seen = view.contentY; root.room = 100 } }
          Timer { interval: 100; running: true; onTriggered: root.seen += " " + view.contentY }
        }
        """
      When 150 milliseconds pass
      Then the property "seen" of "root" is "220 220"

    # Qt lays the cells out one to a line first and then goes nowhere when more of them fit: the
    # current cell is left out of sight.
    @qt-diverges
    Scenario: A grid that gets both sides late shows its current cell
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real room: 0
          property bool seen: false
          GridView {
            id: view; width: root.room; height: root.room
            model: 48; currentIndex: 40; cellWidth: 40; cellHeight: 40
            delegate: Rectangle { width: 30; height: 30 }
          }
          Timer { interval: 50; running: true; onTriggered: root.room = 160 }
          Timer {
            interval: 100; running: true
            onTriggered: root.seen = view.currentItem.y >= view.contentY
              && view.currentItem.y + 40 <= view.contentY + view.height
          }
        }
        """
      When 150 milliseconds pass
      Then the property "seen" of "root" is true

  Rule: A layout may be what gives the length

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          objectName: "root"
          component Page: ColumnLayout {
            property alias view: list
            width: 300; height: 300
            Item { Layout.preferredHeight: 50 }
            ListView {
              id: list; model: 30; Layout.fillWidth: true; Layout.fillHeight: true
              delegate: Rectangle { width: 40; height: 40 }
            }
          }
          Page { id: first; view.currentIndex: 0 }
          Page { id: middle; view.currentIndex: 9 }
          Page { id: last; view.currentIndex: 29 }
          function shows(v) {
            const y = v.currentItem.y - v.contentY
            return v.height > 200 && y >= 0 && y + 40 <= v.height
          }
          property string seen: ""
          function look(of) { seen = of.map(p => shows(p.view)).join(" ") }
          function start() { look([first]) }
          function rest() { look([middle, last]) }
        }
        """
      When 50 milliseconds pass

    Scenario: A list that fills a layout shows its first row
      When the method "start" of "root" is called
      Then the property "seen" of "root" is "true"

    # Qt leaves such a list at its beginning, with a current row further down out of sight.
    @qt-diverges
    Scenario: A list that fills a layout shows its current row wherever that is
      When the method "rest" of "root" is called
      Then the property "seen" of "root" is "true true"
