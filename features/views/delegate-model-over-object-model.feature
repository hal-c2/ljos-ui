# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html
#   https://doc.qt.io/qt-6/qml-qtqml-models-objectmodel.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.model @api-QtQml.Models.ObjectModel.count
Feature: A DelegateModel over an ObjectModel
  An ObjectModel holds items that exist already, and a view shows them as they are. To a
  DelegateModel it is an object like any other: one row, with the object's properties as roles.
  The items stay where they were, and none of them is a row.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"; width: 200; height: 200
        property var view; property string seen
        ObjectModel {
          id: items; objectName: "items"; property int size: 7
          Item { objectName: "a"; height: 30 } Item { objectName: "b"; height: 40 }
        }
        Component { id: row; Rectangle { property string s: [index, modelData.objectName, model.modelData === items, size, model.count].join(" "); implicitWidth: 10; implicitHeight: 20; width: 10; height: 20 } }
        DelegateModel { id: dm; objectName: "dm"; model: items; delegate: row }
        Component { id: list; ListView { width: 100; height: 100; function first() { return itemAtIndex(0) } } }
        Component { id: grid; GridView { width: 100; height: 100; function first() { return itemAtIndex(0) } } }
        Component { id: path; PathView { width: 100; height: 100; path: Path { PathLine { x: 100 } } function first() { return itemAtIndex(0) } } }
        Component { id: repeater; Repeater { function first() { return itemAt(0) } } }
        Component { id: instantiator; Instantiator { function first() { return objectAt(0) } } }
        property var kinds: ({ list, grid, path, repeater, instantiator })
        function show(kind) { view = kinds[kind].createObject(root, { model: dm }) }
        function look() { seen = view.count + ": " + view.first()?.s }
        function add() { items.append(Qt.createQmlObject("import QtQuick; Item { }", root)) }
        function give(what) { dm.model = { items, two: [items, items], three: 3, none: null }[what] }
        function parents() { seen = [items.get(0), items.get(1)].map(i => i.objectName + " " + i.parent).join(", ") }
        function got() { seen = [dm.count, dm.items.count, dm.items.get(0).model.modelData === items].join(" ") }
      }
      """

  Scenario Outline: A <kind> shows one row
    When the method "show" of "root" is called with "<kind>"
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "1: 0 items true 7 2"
    And the property "count" of "dm" is 1
    And the log has no warnings

    Examples:
      | kind         |
      | list         |
      | grid         |
      | path         |
      | repeater     |
      | instantiator |

  Scenario: The items stay the ObjectModel's, and in no item
    When the method "show" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "parents" of "root" is called
    Then the property "seen" of "root" is "a null, b null"

  Scenario: The one row is in the group of all items
    When the method "got" of "root" is called
    Then the property "seen" of "root" is "1 1 true"

  Scenario: An item more is no row more
    When the method "show" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "add" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "1: 0 items true 7 3"

  Scenario Outline: A DelegateModel over an ObjectModel is given <what>
    When the method "show" of "root" is called with "list"
    And 100 milliseconds pass
    And the method "give" of "root" is called with "<what>"
    And 100 milliseconds pass
    Then the property "count" of "dm" is <count>

    Examples:
      | what  | count |
      | items | 1     |
      | two   | 2     |
      | three | 3     |
      | none  | 0     |
