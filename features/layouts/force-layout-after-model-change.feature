# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-grid.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-flow.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-treeview.html
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A layout forced after a model change measures the new delegates
  A Repeater makes its delegates again when its model changes, and a view
  takes its model's rows again. A script that changes a model and then
  calls `forceLayout()` reads what the new delegates give on its next line:
  the forced layout brings the delegates up to date before it measures,
  and does not measure the ones the model had before. That holds also in
  a handler of the model's own change that runs before the Repeater or
  the view has heard of it.

  @qt-parity
  Scenario: A column forced from a handler after its Repeater's model changed has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property var rows: ["a", "b"]
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() { rows = ["a", "b", "c", "d"] }
        Column {
          id: column
          Repeater {
            model: root.rows
            Rectangle { width: 10; height: 20 }
          }
        }
        Connections {
          target: root
          function onRowsChanged() {
            column.forceLayout()
            root.seen = column.height
          }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "80"

  @qt-parity
  Scenario: A row forced after a row was appended to its Repeater's ListModel has the new row
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() {
          rows.append({ h: 40 })
          row.forceLayout()
          seen = row.width + "x" + row.height
        }
        ListModel { id: rows; ListElement { h: 10 } }
        Row {
          id: row
          Repeater {
            model: rows
            Rectangle { width: 30; height: model.h }
          }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "60x40"

  @qt-parity
  Scenario: A grid and a flow forced after their Repeaters' count changed have the new cells
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property int n: 2
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() {
          n = 5
          grid.forceLayout()
          flow.forceLayout()
          seen = grid.width + "x" + grid.height + " " + flow.width + "x" + flow.height
        }
        Grid {
          id: grid
          columns: 2
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
        Flow {
          id: flow
          width: 25
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "20x60 25x60"

  @qt-parity
  Scenario: A list view forced after its model was given anew has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property var rows: ["a", "b"]
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() {
          rows = ["a", "b", "c", "d"]
          list.forceLayout()
          seen = [list.count, list.contentHeight, list.itemAtIndex(3) !== null].join(",")
        }
        ListView {
          id: list
          width: 100; height: 300
          model: root.rows
          delegate: Rectangle { width: 100; height: 20 }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "4,80,true"

  @qt-parity
  Scenario: A list view forced after its count changed has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property int n: 2
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() {
          n = 3
          list.forceLayout()
          seen = [list.count, list.contentHeight, list.itemAtIndex(2) !== null].join(",")
        }
        ListView {
          id: list
          width: 100; height: 300
          model: root.n
          delegate: Rectangle { width: 100; height: 20 }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "3,60,true"

  # Without the forced layout Qt 6.11 still shows "2,40,false" here.
  @qt-parity
  Scenario: A table view forced after its model was given anew has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property var rows: ["a", "b"]
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.grow() }
        function grow() {
          rows = ["a", "b", "c", "d"]
          table.forceLayout()
          seen = [table.rows, table.contentHeight, table.itemAtCell(0, 3) !== null].join(",")
        }
        TableView {
          id: table
          width: 100; height: 300
          model: root.rows
          delegate: Rectangle { implicitWidth: 100; implicitHeight: 20 }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "4,80,true"

  # Without the forced layout Qt 6.11 still shows "1,20,false" here.
  @qt-parity
  Scenario: A tree view forced after it was given another model has the new rows
    Given the QML:
      """qml
      import QtQuick
      import Qt.labs.qmlmodels
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
        Timer { id: later; objectName: "later"; interval: 10; onTriggered: root.swap() }
        function swap() {
          tree.model = more
          tree.forceLayout()
          seen = [tree.rows, tree.contentHeight, tree.itemAtCell(0, 2) !== null].join(",")
        }
        TreeModel { id: one; rows: [{ name: "a" }]; TableModelColumn { display: "name" } }
        TreeModel { id: more; rows: [{ name: "a" }, { name: "b" }, { name: "c" }]; TableModelColumn { display: "name" } }
        TreeView {
          id: tree
          width: 100; height: 300
          model: one
          delegate: Rectangle { implicitWidth: 100; implicitHeight: 20 }
        }
      }
      """
    When the method "start" of "later" is called
    And 20 milliseconds pass
    Then the property "seen" of "root" is "3,60,true"

  # Qt 6.11 runs this handler before the Repeater hears of the change, and
  # its forced layout measures the old delegates ("40"). Ljós brings them
  # up to date first, as forceLayout() says it lays out what there is now.
  @qt-diverges
  Scenario: A column forced in the handler of its model's own change has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property var rows: ["a", "b"]
        property string seen: ""
        function grow() { rows = ["a", "b", "c", "d"] }
        onRowsChanged: {
          column.forceLayout()
          seen = column.height
        }
        Column {
          id: column
          Repeater { model: root.rows; Rectangle { width: 10; height: 20 } }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "80"

  # Qt 6.11 runs this handler before the Repeater and the view hear of the
  # change, and their forced layouts measure the old delegates ("25x20 2,40").
  @qt-diverges
  Scenario: A flow and a list view forced in the handler of their count's own change have the new delegates
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property int n: 2
        property string seen: ""
        function more() { n = 5 }
        onNChanged: {
          flow.forceLayout()
          list.forceLayout()
          seen = flow.width + "x" + flow.height + " " + [list.count, list.contentHeight].join(",")
        }
        Flow {
          id: flow
          width: 25
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
        ListView {
          id: list
          width: 100; height: 300
          model: root.n
          delegate: Rectangle { width: 100; height: 20 }
        }
      }
      """
    When the method "more" of "root" is called
    Then the property "seen" of "root" is "25x60 5,100"

  # Ljós.Layout's Row, Column, Box and Grid are one arrangement, whose
  # forceLayout() (#1315) brings its Repeaters up to date as a positioner's
  # does (#1372).
  @ljos-only
  Scenario: A Ljós Column forced in the handler of its model's own change has the new rows
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property list<string> rows: ["a", "b"]
        property real seen: -1
        function grow() { rows = ["a", "b", "c", "d"] }
        onRowsChanged: {
          column.forceLayout()
          seen = column.height
        }
        Column {
          id: column
          Repeater { model: root.rows; Rectangle { width: 10; height: 20 } }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is 80

  @ljos-only
  Scenario: A Ljós Row and Grid forced in the handler of their count's own change have the new children
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property int n: 2
        property string seen: ""
        function grow() { n = 5 }
        onNChanged: {
          row.forceLayout()
          grid.forceLayout()
          seen = `${row.width}x${row.height} ${grid.width}x${grid.height}`
        }
        Row {
          id: row
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
        Grid {
          id: grid
          columns: 2
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "50x20 20x60"

  @ljos-only
  Scenario: A Ljós Box forced in the handler of its count's own change has the new children
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property int n: 2
        property string seen: ""
        function grow() { n = 5 }
        onNChanged: {
          box.forceLayout()
          seen = `${box.width}x${box.height}`
        }
        Box {
          id: box
          direction: Box.Column
          Repeater { model: root.n; Rectangle { width: 10; height: 20 } }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "10x100"
