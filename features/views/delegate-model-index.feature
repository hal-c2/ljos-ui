# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodelgroup.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.itemsIndex @api-QtQml.Models.DelegateModelGroup.move
Feature: The index of a delegate of a DelegateModel is its row in the model
  Items are moved in a group, or left out by the group a view shows, and the model's rows
  stay where they are. A delegate's index is its row in the model; its place among the items
  is DelegateModel.itemsIndex.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 200; height: 300
        property string shown
        function look() { shown = Array.from({ length: list.count }, (_, i) => list.itemAtIndex(i).s).join(", ") }
        function moved() { dm.items.move(0, 2, 1) }
        function movedOne() { dm.items.move(0, 1, 1) }
        function movedBack() { dm.items.move(0, 2, 1); dm.items.move(2, 0, 1) }
        function added() { lm.append({ a: "n" }) }
        function rowMoved() { lm.move(0, 2, 1) }
        function inserted() { lm.insert(0, { a: "n" }) }
        function removed() { lm.remove(1) }
        function put() { dm.items.insert(1, { a: "syn" }) }
        function pick() { dm.items.addGroups(1, 2, "selected"); dm.filterOnGroup = "selected" }
        ListModel { id: lm; ListElement { a: "x" } ListElement { a: "y" } ListElement { a: "z" } }
        DelegateModel {
          id: dm; objectName: "dm"; model: lm; groups: DelegateModelGroup { name: "selected" }
          delegate: Item {
            height: 20; property string s: [index, a, model.index, DelegateModel.itemsIndex].join(" ")
          }
        }
        ListView { id: list; objectName: "list"; anchors.fill: parent; model: dm }
      }
      """
    When 100 milliseconds pass

  Scenario Outline: The rows after "<change>"
    When the method "<change>" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"

    Examples:
      | change   | shown                                    |
      | look     | 0 x 0 0, 1 y 1 1, 2 z 2 2                |
      | moved    | 1 y 1 0, 2 z 2 1, 0 x 0 2                |
      | rowMoved | 0 y 0 0, 1 z 1 1, 2 x 2 2                |
      | inserted | 0 n 0 0, 1 x 1 1, 2 y 2 2, 3 z 3 3       |
      | removed  | 0 x 0 0, 1 z 1 1                         |
      | put      | 0 x 0 0, -1 syn -1 1, 1 y 1 2, 2 z 2 3   |
      | pick     | 1 y 1 1, 2 z 2 2                         |

  # A new row goes before the first item of a later row that no script moved,
  # and after every row's item when there is none.
  Scenario Outline: The rows after items were moved ("<how>"), and then "<change>"
    When the method "<how>" of "root" is called
    And 100 milliseconds pass
    And the method "<change>" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "shown" of "root" is "<shown>"

    Examples:
      | how       | change   | shown                                           |
      | moved     | rowMoved | 0 y 0 0, 1 z 1 1, 2 x 2 2                       |
      | moved     | inserted | 0 n 0 0, 2 y 2 1, 3 z 3 2, 1 x 1 3              |
      | moved     | added    | 1 y 1 0, 2 z 2 1, 0 x 0 2, 3 n 3 3              |
      | moved     | removed  | 1 z 1 0, 0 x 0 1                                |
      | movedOne  | inserted | 0 n 0 0, 2 y 2 1, 1 x 1 2, 3 z 3 3              |
      | movedBack | inserted | 0 n 0 0, 1 x 1 1, 2 y 2 2, 3 z 3 3              |
      | put       | inserted | 0 n 0 0, 1 x 1 1, -1 syn -1 2, 2 y 2 3, 3 z 3 4 |
      | put       | added    | 0 x 0 0, -1 syn -1 1, 1 y 1 2, 2 z 2 3, 3 n 3 4 |
