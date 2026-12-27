# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#layoutChanged-signal
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#syncView-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

Feature: When a TableView says that it was laid out
  layoutChanged comes once for all that changed since the last frame,
  however many rows were appended or sizes set. It comes at once for
  forceLayout() and where a scroll brings a row or a column in or takes one
  out. The first one comes before the Component.onCompleted of the file the
  view is in.

  Background:
    Given the file "Told.qml":
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      TableView {
        objectName: "root"; width: 100; height: 100
        property int told: 0; property int now: 0; property string out: ""
        property alias cells: tm
        property Component other: Component { Item { implicitWidth: 40; implicitHeight: 10 } }
        delegate: Item { implicitWidth: 40; implicitHeight: 20 }
        model: TableModel {
          id: tm
          TableModelColumn { display: "a" } TableModelColumn { display: "b" }
          rows: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19].map(i => ({ a: i, b: i }))
        }
        onLayoutChanged: told++
        function after() { out = now + " then " + (told - now) }
      }
      """
    And the file "Pair.qml":
      """qml
      import QtQuick
      Item {
        objectName: "root"; width: 300; height: 100; property string out: ""
        property Told main: Told { parent: root; objectName: "main" }
        property Told side: Told { parent: root; objectName: "side"; x: 150; syncView: root.main }
        id: root
        function after() { out = main.told + " " + side.told }
      }
      """

  @qt-parity
  Scenario Outline: The first layout is told once, before Component.onCompleted: <view>
    Given the QML:
      """qml
      import QtQuick
      Told { <members>; Component.onCompleted: now = told }
      """
    When 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "1 then 0"

    Examples:
      | view                 | members                |
      | with rows            | rowSpacing: 1          |
      | without a model      | model: undefined       |
      | without a delegate   | delegate: null         |
      | without a size       | width: 0; height: 0    |
      | scrolled already     | contentY: 5; model: 20 |

  @qt-parity
  Scenario: The first layout is told once for a view that fills its parent and is before its model
    Given the QML:
      """qml
      import QtQuick; import Qt.labs.qmlmodels
      Item {
        objectName: "root"; width: 90; height: 90; property string out: ""; property int now: 0
        Told { id: view; objectName: "view"; anchors.fill: parent; model: late }
        TableModel { id: late; TableModelColumn { display: "a" } rows: [{ a: 0 }, { a: 1 }] }
        Component.onCompleted: now = view.told
        function after() { out = now + " then " + (view.told - now) + ", " + view.rows }
      }
      """
    When 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "1 then 0, 2"

  @qt-parity
  Scenario Outline: In Component.onCompleted: <change>
    Given the QML:
      """qml
      import QtQuick
      Told { Component.onCompleted: { <change>; now = told } }
      """
    When 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "<out>"

    Examples:
      | change                                                                | out      |
      | for (let i = 0; i < 10; ++i) cells.appendRow({ a: i, b: i })          | 1 then 1 |
      | height = 60                                                           | 1 then 1 |
      | forceLayout()                                                         | 2 then 0 |

  @qt-parity
  Scenario Outline: Told once, after the turn: <change>
    Given the QML:
      """qml
      import QtQuick
      Told {
        function prepare() { <before> }
        function go() { told = 0; <change>; now = told }
      }
      """
    When 50 milliseconds pass
    And the method "prepare" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "0 then 1"

    Examples:
      | change                                                       | before                         |
      | for (let i = 0; i < 10; ++i) cells.appendRow({ a: i, b: i }) |                                |
      | cells.appendRow({ a: 1, b: 1 })                              |                                |
      | cells.appendRow({ a: 1, b: 1 })                              | cells.clear()                  |
      | cells.insertRow(0, { a: 1, b: 1 })                           |                                |
      | cells.removeRow(0)                                           |                                |
      | cells.removeRow(19)                                          |                                |
      | cells.moveRow(0, 2)                                          |                                |
      | cells.clear()                                                |                                |
      | model = 5                                                    |                                |
      | model = null                                                 |                                |
      | delegate = other                                             |                                |
      | delegate = null                                              |                                |
      | delegate = other                                             | delegate = null                |
      | width = 90                                                   |                                |
      | width = 0                                                    |                                |
      | height = 130                                                 |                                |
      | height = 101                                                 |                                |
      | rowSpacing = 2                                               |                                |
      | rowSpacing = 2                                               | model = 1                      |
      | rowSpacing = 2; columnSpacing = 2                            |                                |
      | setColumnWidth(0, 50)                                        |                                |
      | setRowHeight(0, 30)                                          |                                |
      | clearColumnWidths()                                          | setColumnWidth(0, 50)          |
      | clearRowHeights()                                            | setRowHeight(0, 30)            |
      | columnWidthProvider = c => 45                                |                                |
      | rowHeightProvider = r => 25                                  |                                |
      | rowHeightProvider = r => 20                                  |                                |
      | rowHeightProvider = undefined                                | rowHeightProvider = r => 25    |
      | cells.appendRow({ a: 1, b: 1 }); contentY = 5                |                                |
      | rowSpacing = 2; contentY = 5                                 |                                |

  @qt-parity
  Scenario Outline: Told at once: <change>
    Given the QML:
      """qml
      import QtQuick
      Told {
        function prepare() { <before> }
        function go() { told = 0; <change>; now = told }
      }
      """
    When 50 milliseconds pass
    And the method "prepare" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "<times> then 0"

    Examples:
      | change                       | before        | times |
      | forceLayout()                |               | 1     |
      | forceLayout()                | cells.clear() | 1     |
      | forceLayout(); forceLayout() |               | 2     |
      | model = 3; forceLayout()     |               | 1     |
      | contentY = 5                 |               | 1     |
      | contentY = 20                | contentY = 5  | 1     |
      | contentX = 5                 | width = 80    | 0     |
      | contentX = 5                 | width = 40    | 1     |
      | contentY = 5; contentY = 10  |               | 1     |
      | contentY = 5; contentY = 0   |               | 2     |

  @qt-parity
  Scenario Outline: Not told: <change>
    Given the QML:
      """qml
      import QtQuick
      Told {
        selectionModel: ItemSelectionModel {}
        function prepare() { <before> }
        function go() { told = 0; <change>; now = told }
      }
      """
    When 50 milliseconds pass
    And the method "prepare" of "root" is called
    And 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "0 then 0"

    Examples:
      | change                                                                            | before                |
      | contentY = 10                                                                     | contentY = 5          |
      | cells.setRow(0, { a: 100, b: 100 })                                               |                       |
      | setColumnWidth(0, 50)                                                             | setColumnWidth(0, 50) |
      | model = 5                                                                         | model = 5             |
      | moveColumn(0, 0)                                                                  |                       |
      | visible = false                                                                   |                       |
      | reuseItems = false                                                                |                       |
      | selectionModel.setCurrentIndex(index(1, 0), ItemSelectionModel.SelectCurrent)     |                       |

  @qt-parity
  Scenario: A view that shows another row tells once
    Given the QML:
      """qml
      import QtQuick
      Told { model: 40; function go() { told = 0; positionViewAtRow(20, TableView.AlignTop) } function end() { out = told + " " + topRow } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "end" of "root" is called
    Then the property "out" of "root" is "1 20"

  @qt-parity
  Scenario Outline: Synced views: <change>
    Given the QML:
      """qml
      import QtQuick
      Pair { function go() { main.told = side.told = 0; <change> } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "<main and side>"

    Examples:
      | change                     | main and side |
      | main.contentY = 5          | 1 1           |
      | side.contentY = 5          | 1 1           |
      | main.setColumnWidth(0, 60) | 1 1           |
      | main.forceLayout()         | 1 1           |
      | side.forceLayout()         | 0 1           |
      | side.width = 90            | 0 1           |
      | side.model = 12            | 0 1           |

  @qt-parity
  Scenario: A handler reads what was laid out
    Given the QML:
      """qml
      import QtQuick
      Told {
        onLayoutChanged: out = [topRow, bottomRow, contentY, itemAtCell(Qt.point(0, bottomRow))?.y, contentHeight].join(" ")
        function go() { contentY = 65 }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "3 8 65 160 400"

  @qt-parity
  Scenario: forceLayout() in a handler does nothing but warn
    Given the QML:
      """qml
      import QtQuick
      Told {
        property bool again: false
        onLayoutChanged: if (again) { again = false; const before = told; forceLayout(); out = "nested " + (told - before) }
        function go() { again = true; forceLayout() }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "nested 0"
    And the log has 1 warnings matching "Cannot do an immediate re-layout during an ongoing layout!"

  @qt-parity
  Scenario: What a handler changes is told after it
    Given the QML:
      """qml
      import QtQuick
      Told {
        property bool nested: false
        onLayoutChanged: { const before = told; if (columnWidth(0) !== 60) setColumnWidth(0, 60); nested = nested || told !== before }
        function go() { clearColumnWidths(); told = 0 }
        function end() { out = nested + " " + told + " " + columnWidth(0) }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 100 milliseconds pass
    And the method "end" of "root" is called
    Then the property "out" of "root" is "false 2 60"

  @qt-parity
  Scenario: A handler may scroll the view
    Given the QML:
      """qml
      import QtQuick
      Told {
        property bool nested: false; property bool on: false
        onLayoutChanged: { const before = told; if (on && contentY < 10) contentY += 5; nested = nested || told !== before }
        function go() { on = true; told = 0; forceLayout() }
        function end() { out = nested + " " + contentY + " " + told }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 100 milliseconds pass
    And the method "end" of "root" is called
    Then the property "out" of "root" is "false 10 2"

  # Qt has the rows it had until the next frame. In Ljós a view is laid out
  # as soon as its model changes, so a script never reads a count its model
  # does not have; the signal comes as often as on Qt.
  @qt-diverges
  Scenario: rows is right at once, and the signal comes once
    Given the QML:
      """qml
      import QtQuick
      Told {
        property int read: 0
        function go() { told = 0; for (let i = 0; i < 10; ++i) cells.appendRow({ a: i, b: i }); read = rows; now = told }
        function end() { after(); out = read + ", " + out }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "end" of "root" is called
    Then the property "out" of "root" is "30, 0 then 1"

  # Qt tells for each row that comes into sight or leaves it on the way,
  # before the view is where it was scrolled to.
  @qt-diverges
  Scenario: A scroll over several rows is told once
    Given the QML:
      """qml
      import QtQuick
      Told { function go() { told = 0; contentY = 65; now = told } }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    And 50 milliseconds pass
    And the method "after" of "root" is called
    Then the property "out" of "root" is "1 then 0"
