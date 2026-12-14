# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-column.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-grid.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-flow.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#forceLayout-method
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A layout forced after a model change measures the new delegates
  A Repeater makes its delegates again when its model changes, and a view
  takes its model's rows again. A script that changes a model and then
  calls `forceLayout()` reads what the new delegates give on its next line:
  the forced layout brings the delegates up to date before it measures,
  and does not measure the ones the model had before.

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
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "80"

  Scenario: A row forced after a row was appended to its Repeater's ListModel has the new row
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string seen: ""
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
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "60x40"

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
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "20x60 25x60"

  Scenario: A list view forced after its model was given anew has the new rows
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property var rows: ["a", "b"]
        property int n: 2
        property string seen: ""
        function grow() {
          rows = ["a", "b", "c", "d"]
          byList.forceLayout()
          n = 3
          byCount.forceLayout()
          seen = [byList.count, byList.contentHeight, byList.itemAtIndex(3) !== null].join(",")
            + " " + [byCount.count, byCount.contentHeight, byCount.itemAtIndex(2) !== null].join(",")
        }
        ListView {
          id: byList
          width: 100; height: 300
          model: root.rows
          delegate: Rectangle { width: 100; height: 20 }
        }
        ListView {
          id: byCount
          width: 100; height: 300
          model: root.n
          delegate: Rectangle { width: 100; height: 20 }
        }
      }
      """
    When the method "grow" of "root" is called
    Then the property "seen" of "root" is "4,80,true 3,60,true"
