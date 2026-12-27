# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-listview.html#delegate-prop
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html#delegate-prop
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#delegate-prop
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

Feature: A delegate that is no Item
  A view shows items. Given a delegate that is something else it says so
  once, where that delegate is written and not for each row, and goes on
  without it: the rows count, and there is no item to ask for.

  @qt-parity
  Scenario Outline: A <view> says once where the delegate is
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item { objectName: "root"
        width: 200; height: 200
        <view> { anchors.fill: parent; model: 3; <members>
          delegate: <delegate> }
      }
      """
    When 50 milliseconds pass
    Then the log has 1 warnings matching "must be of Item type"
    And the log has a warning matching "Scenario\.qml:6:21: QML Component: Delegate must be of Item type"

    Examples:
      | view     | delegate                  | members                                            |
      | ListView | QtObject {}               |                                                    |
      | ListView | Component { QtObject {} } |                                                    |
      | GridView | QtObject {}               |                                                    |
      | PathView | QtObject {}               | path: Path { PathLine { x: 100; y: 100 } }         |
      | Repeater | QtObject {}               |                                                    |
      | Repeater | Component { QtObject {} } |                                                    |
      | ComboBox | QtObject {}               | Component.onCompleted: popup.open()                |

  @qt-parity
  Scenario: Other rows are not told of again
    Given the QML:
      """qml
      import QtQuick
      ListView { objectName: "root"
        width: 200; height: 200; delegate: QtObject {}
        model: ListModel { id: rows; ListElement { a: 1 } }
        function add() { rows.append({ a: 2 }); rows.append({ a: 3 }) }
        function other() { model = 4 }
      }
      """
    When 50 milliseconds pass
    And the method "add" of "root" is called
    And 50 milliseconds pass
    And the method "other" of "root" is called
    And 50 milliseconds pass
    Then the property "count" of "root" is 4
    And the log has 1 warnings matching "must be of Item type"

  @qt-parity
  Scenario: Another delegate is told of as well
    Given the QML:
      """qml
      import QtQuick
      ListView { objectName: "root"
        width: 200; height: 200; model: 2; delegate: one
        Component { id: one; QtObject {} }
        Component { id: two; QtObject {} }
        function other() { delegate = two }
      }
      """
    When 50 milliseconds pass
    And the method "other" of "root" is called
    And 50 milliseconds pass
    Then the log has 1 warnings matching "Scenario\.qml:4:9: QML Component: Delegate must be of Item type"
    And the log has 1 warnings matching "Scenario\.qml:5:9: QML Component: Delegate must be of Item type"

  # Qt says it three times here: one more than such a delegate is given.
  @qt-diverges
  Scenario: The same delegate given again is told of again
    Given the QML:
      """qml
      import QtQuick
      ListView { objectName: "root"
        width: 200; height: 200; model: 2; delegate: bad
        Component { id: bad; QtObject {} }
        Component { id: good; Item { height: 20 } }
        function turn(d) { delegate = d }
        function toGood() { delegate = good }
        function toBad() { delegate = bad }
      }
      """
    When 50 milliseconds pass
    And the method "toGood" of "root" is called
    And 50 milliseconds pass
    And the method "toBad" of "root" is called
    And 50 milliseconds pass
    Then the log has 2 warnings matching "Scenario\.qml:4:9: QML Component: Delegate must be of Item type"

  @qt-parity
  Scenario Outline: The delegate of a DelegateModel is told of where it is written: <view>
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item { objectName: "root"
        <view> {
          width: 200; height: 200
          model: DelegateModel { model: 2
            delegate: QtObject {} }
        }
      }
      """
    When 50 milliseconds pass
    Then the log has 1 warnings matching "must be of Item type"
    And the log has a warning matching "Scenario\.qml:7:23: QML Component: Delegate must be of Item type"

    Examples:
      | view     |
      | ListView |
      | Repeater |

  @qt-parity
  Scenario Outline: The objects of an ObjectModel are told of once, where the <view> is
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item { objectName: "root"
        <view> {
          width: 200; height: 200; <members>
          model: ObjectModel { QtObject {} QtObject {} }
        }
      }
      """
    When 50 milliseconds pass
    Then the log has 1 warnings matching "must be of Item type"
    And the log has a warning matching "Scenario\.qml:4:9: QML <view>: Delegate must be of Item type"

    Examples:
      | view     | members                                    |
      | ListView |                                            |
      | PathView | path: Path { PathLine { x: 100; y: 100 } } |

  @qt-parity
  Scenario: A ListView has the rows and no item for them
    Given the QML:
      """qml
      import QtQuick
      ListView { objectName: "root"
        width: 200; height: 200; model: 3; property string out: ""
        delegate: QtObject {}
        function go() { out = [count, itemAtIndex(0) === null, itemAt(1, 1) === null, currentItem === null, contentItem.children.length].join(" ") }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "3 true true true 0"

  @qt-parity
  Scenario: A Repeater adds null and removes nothing
    Given the QML:
      """qml
      import QtQuick
      Item { objectName: "root"
        property string out: ""
        Repeater {
          id: rep; model: 2; delegate: QtObject {}
          onItemAdded: (index, item) => out += index + " " + item + ", "
          onItemRemoved: out += "removed, "
        }
        function go() { out += rep.count + " " + rep.itemAt(0); rep.model = 0; out += ", " + rep.count }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "0 null, 1 null, 2 null, 0"

  @qt-parity
  Scenario: A TableView makes room for the cells
    Given the QML:
      """qml
      import QtQuick
      TableView { objectName: "root"
        width: 200; height: 200; model: 3; property string out: ""; property int told: 0
        delegate: QtObject { property real x: 7; property real implicitHeight: 9 }
        onLayoutChanged: told++
        function go() { out = [told, rows, columns, topRow, bottomRow, contentWidth, contentHeight, rowHeight(0), columnWidth(0)].join(" ") }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "1 3 1 0 2 50 150 50 50"

  # Qt says "TableView: delegate is not an item: 0" for each cell, without a
  # place, and shows an empty item it makes itself there. Ljós says it as
  # the other views do, and has no item where the file gave none.
  @qt-diverges
  Scenario Outline: A <view> says once where the delegate is and has no item for a cell
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item { objectName: "root"
        width: 200; height: 200; property string out: ""
        <view> { id: view; anchors.fill: parent; model: 3
          delegate: QtObject {} }
        function go() { view.contentY = 5; view.forceLayout(); out = String(view.itemAtCell(Qt.point(0, 0))) }
      }
      """
    When 50 milliseconds pass
    And the method "go" of "root" is called
    Then the property "out" of "root" is "null"
    And the log has 1 warnings matching "."
    And the log has a warning matching "Scenario\.qml:6:21: QML Component: Delegate must be of Item type"

    Examples:
      | view                 |
      | TableView            |
      | VerticalHeaderView   |
      | HorizontalHeaderView |
