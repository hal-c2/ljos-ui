# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-pathview.html
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-treeview.html#expand-method
#   https://doc.qt.io/qt-6/qml-qtqml-qtobject.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A view makes the rows of a model change when it next lays out
  A model may change many times in one handler. A view lays out once for
  all of them, later: a row that came and went in between is never
  made, and a view that is to be destroyed makes none at all.

  Rule: A view that was told to go makes nothing more

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made: 0; property int told: 0; property int before: 0; property Item v: null
          ListModel { id: feed }
          component D: Item { implicitWidth: 20; implicitHeight: 20; width: 20; height: 20
            Component.onCompleted: root.made++; Component.onDestruction: root.told++ }
          Component { id: path; PathView { anchors.fill: parent; model: feed; delegate: D {}
            path: Path { PathLine { x: 90 } } } }
          Component { id: list; ListView { anchors.fill: parent; model: feed; delegate: D {} } }
          Component { id: grid; GridView { anchors.fill: parent; model: feed; delegate: D {} } }
          Component { id: table; TableView { anchors.fill: parent; model: feed; delegate: D {} } }
          function show(name) { fill(2); v = { path, list, grid, table }[name].createObject(root) }
          function fill(n) { for (let i = 0; i < n; ++i) feed.append({ n: i }) }
          function go() { before = made; made = 0; v.destroy(); fill(5) }
          function pass() { before = made; made = 0; feed.insert(0, { n: 9 }); feed.remove(0) }
        }
        """

    Scenario Outline: Rows a <view> gets after its destroy() are not made
      When the method "show" of "root" is called with "<view>"
      And 100 milliseconds pass
      And the method "go" of "root" is called
      And 100 milliseconds pass
      Then the property "before" of "root" is 2
      And the property "made" of "root" is 0
      And the property "told" of "root" is 2

      Examples:
        | view  |
        | path  |
        | list  |
        | grid  |
        | table |

    Scenario Outline: A row that comes to a <view> and goes at once is not made
      When the method "show" of "root" is called with "<view>"
      And 100 milliseconds pass
      And the method "pass" of "root" is called
      And 100 milliseconds pass
      Then the property "before" of "root" is 2
      And the property "made" of "root" is 0
      And the property "told" of "root" is 0

      Examples:
        | view  |
        | path  |
        | table |

  Rule: A PathView knows its new count and current row at once

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made: 0; property string now: ""; property string then: ""
          ListModel { id: feed }
          PathView { id: v; anchors.fill: parent; model: feed; highlightMoveDuration: 0
            path: Path { PathLine { x: 90 } }
            delegate: Item { required property int n; width: 10; height: 10
              Component.onCompleted: root.made++ } }
          Component.onCompleted: { for (let i = 0; i < 4; ++i) feed.append({ n: i }); v.currentIndex = 1 }
          function told() { return v.count + " " + v.currentIndex + " " + (v.currentItem ? v.currentItem.n : "none") + " " + made }
          function look() { then = told() }
          function move(from, to, n) { made = 0; feed.move(from, to, n); now = told() }
          function append() { made = 0; feed.append({ n: 9 }); now = told() }
          function clear() { made = 0; feed.clear(); now = told() }
          function removeCurrent() { made = 0; feed.remove(1); now = told() }
          function insertFirst() { made = 0; feed.insert(0, { n: 9 }); now = told() }
          function removeTwo() { made = 0; feed.remove(0, 2); now = told() }
          function appendAndGo(mode) { append(); v.positionViewAtIndex(4, mode); now = (v.itemAtIndex(4) !== null) + " " + made }
          function beginning() { appendAndGo(PathView.Beginning) } function center() { appendAndGo(PathView.Center) }
          function end() { appendAndGo(PathView.End) } function contain() { appendAndGo(PathView.Contain) }
        }
        """

    @api-QtQuick.PathView.currentIndex
    Scenario Outline: Moving <count> rows from <from> to <to> leaves row 1's item the current one
      When 100 milliseconds pass
      And the method "move" of "root" is called with <from>, <to>, <count>
      Then the property "now" of "root" is "4 <current> 1 0"
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "then" of "root" is "4 <current> 1 0"

      Examples:
        | from | to | count | current |
        | 0    | 2  | 1     | 0       |
        | 2    | 0  | 1     | 2       |
        | 1    | 3  | 1     | 3       |
        | 3    | 0  | 1     | 2       |
        | 0    | 2  | 2     | 3       |
        | 2    | 3  | 1     | 1       |

    @api-QtQuick.PathView.count @api-QtQuick.PathView.currentItem
    Scenario Outline: After <what> the view says "<now>", and "<then>" once it is laid out
      When 100 milliseconds pass
      And the method "<way>" of "root" is called
      Then the property "now" of "root" is "<now>"
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "then" of "root" is "<then>"

      Examples:
        | what                                 | way           | now        | then       |
        | a row is appended                    | append        | 5 1 1 0    | 5 1 1 1    |
        | a row is put in first                | insertFirst   | 5 2 1 0    | 5 2 1 1    |
        | the current row is removed           | removeCurrent | 3 1 none 0 | 3 1 2 0    |
        | the current row and the one above go | removeTwo     | 2 0 none 0 | 2 0 2 0    |
        | the model is cleared                 | clear         | 0 0 none 0 | 0 0 none 0 |

    # Contain asks for nothing where the row is in sight already, so nothing is laid out for it.
    @api-QtQuick.PathView.positionViewAtIndex
    Scenario Outline: A new row that is gone to with <mode> is <when>
      When 100 milliseconds pass
      And the method "<way>" of "root" is called
      Then the property "now" of "root" is "<now>"

      Examples:
        | mode      | way       | when                 | now     |
        | Beginning | beginning | made at once         | true 1  |
        | Center    | center    | made at once         | true 1  |
        | End       | end       | made at once         | true 1  |
        | Contain   | contain   | made with the others | false 0 |

  Rule: A TableView keeps the rows it shows until it is laid out

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property string now: ""; property string then: ""
          ListModel { id: feed; ListElement { n: 0 } ListElement { n: 1 } }
          TableView { id: v; anchors.fill: parent; model: feed; selectionModel: ItemSelectionModel {}
            delegate: Item { required property int n; required property bool current
              implicitWidth: 10; implicitHeight: 30 } }
          function told() { return v.rows + " " + v.contentHeight + " " + (v.itemAtCell(0, 2) ? "made" : "none") }
          function look() { then = told() }
          function append() { feed.append({ n: 9 }); now = told() }
          function widen() { feed.append({ n: 9 }); v.width = 150; now = told() }
          function scroll() { feed.append({ n: 9 }); v.contentY = 5; now = told() }
          function space() { feed.append({ n: 9 }); v.rowSpacing = 5; now = told() }
          function pick() { feed.append({ n: 9 })
            v.selectionModel.setCurrentIndex(v.index(1, 0), ItemSelectionModel.Select)
            now = told() + " " + v.currentRow + " " + v.itemAtCell(0, 1).current }
          function force() { feed.append({ n: 9 }); v.forceLayout(); now = told() }
          function clear() { feed.clear(); now = told() }
          function bare() { v.delegate = null; v.forceLayout(); feed.append({ n: 9 }); now = told() }
        }
        """

    @api-QtQuick.TableView.rows @api-QtQuick.TableView.forceLayout
    Scenario Outline: After <what> it says "<now>", and "<then>" once it is laid out
      When 100 milliseconds pass
      And the method "<way>" of "root" is called
      Then the property "now" of "root" is "<now>"
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "then" of "root" is "<then>"

      Examples:
        | what                                       | way    | now              | then       |
        | a row is appended                          | append | 2 60 none        | 3 90 made  |
        | a row is appended and it resized           | widen  | 2 60 none        | 3 90 made  |
        | a row is appended and it scrolled          | scroll | 2 60 none        | 3 90 made  |
        | a row is appended and its rows spread      | space  | 2 60 none        | 3 100 made |
        | a row is appended and row 1 is current     | pick   | 2 60 none 1 true | 3 90 made  |
        | a row is appended and it is laid out       | force  | 3 90 made        | 3 90 made  |
        | the model is cleared                       | clear  | 2 60 none        | 0 0 none   |
        | a row is appended and it lost its delegate | bare   | 2 0 none         | 3 0 none   |

  Rule: A TreeView shows the rows of an expanded one once it is laid out

    Background:
      Given the QML:
        """qml
        import QtQuick
        import Qt.labs.qmlmodels
        Item {
          id: root; objectName: "root"; width: 200; height: 200
          property int made: 0; property string now: ""; property string then: ""
          TreeView { id: v; anchors.fill: parent
            model: TreeModel { TableModelColumn { display: "t" }
              rows: [{ t: "a", rows: [{ t: "a1" }, { t: "a2" }] }, { t: "b" }] }
            delegate: Item { required property bool expanded; implicitWidth: 10; implicitHeight: 30
              Component.onCompleted: root.made++ } }
          function told() { return v.rows + " " + v.itemAtCell(0, 0).expanded + " " + made }
          function look() { then = told() }
          function expand() { made = 0; v.expand(0); now = told() }
          function force() { made = 0; v.expand(0); v.forceLayout(); now = told() }
          function both() { made = 0; v.expand(0); v.collapse(0); now = told() }
        }
        """

    @api-QtQuick.TreeView.expand @api-QtQuick.TreeView.collapse
    Scenario Outline: <what> gives "<now>", and "<then>" once it is laid out
      When 100 milliseconds pass
      And the method "<way>" of "root" is called
      Then the property "now" of "root" is "<now>"
      When 100 milliseconds pass
      And the method "look" of "root" is called
      Then the property "then" of "root" is "<then>"

      Examples:
        | what                              | way    | now       | then      |
        | Expanding a row                   | expand | 2 true 0  | 4 true 2  |
        | Expanding a row and laying it out | force  | 4 true 2  | 4 true 2  |
        | Expanding a row and collapsing it | both   | 2 false 0 | 2 false 0 |
