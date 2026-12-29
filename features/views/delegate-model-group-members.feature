# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#items-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodel.html#persistedItems-prop
#   https://doc.qt.io/qt-6/qml-qtqml-models-delegatemodelgroup.html
# Verified on Qt 6.11.2 and Qt 6.12.1 (qml6, offscreen).

@qt-parity @api-QtQml.Models.DelegateModel.items @api-QtQml.Models.DelegateModel.persistedItems @api-QtQml.Models.DelegateModelGroup.includeByDefault
Feature: What a file gives the two groups every DelegateModel has
  A DelegateModel has its items and its persistedItems from the start, so
  its file can give them members: whether they take the new items, and
  what to do when they change.

  Background:
    Given the file "Rows.qml":
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root
        width: 200; height: 200
        required property DelegateModel rows
        property alias list: list
        property string out
        property bool on
        property int calls
        function counts() { out = [rows.count, rows.items.count, rows.persistedItems.count, list.count].join(" ") }
        function turnOn() { on = true }
        function add() { list.words.append({ word: "c" }) }
        ListView {
          id: list
          property ListModel words: ListModel { ListElement { word: "a" } ListElement { word: "b" } }
          anchors.fill: parent; model: root.rows
        }
      }
      """

  Scenario Outline: With <members> the counts are <first>, and <then> with a row more
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Rows {
        id: root; objectName: "root"
        rows: DelegateModel {
          model: root.list.words; delegate: Item { height: 20 }
          <members>
        }
      }
      """
    When 100 milliseconds pass
    And the method "counts" of "root" is called
    Then the property "out" of "root" is "<first>"
    When the method "add" of "root" is called
    And 100 milliseconds pass
    And the method "counts" of "root" is called
    Then the property "out" of "root" is "<then>"
    And the log has no warnings

    Examples:
      | members                                                                                                                                       | first   | then    |
      | items.objectName: "all"                                                                                                                       | 2 2 0 2 | 3 3 0 3 |
      | items.includeByDefault: false                                                                                                                 | 0 0 0 0 | 0 0 0 0 |
      | items { includeByDefault: false; objectName: "all" }                                                                                          | 0 0 0 0 | 0 0 0 0 |
      | persistedItems.includeByDefault: true                                                                                                         | 2 2 2 2 | 3 3 3 3 |
      | items.includeByDefault: false; filterOnGroup: "sel"; groups: [DelegateModelGroup { name: "sel"; includeByDefault: true }]                     | 2 0 0 2 | 3 0 0 3 |

  Scenario: Taking new items later leaves the rows there are as they are
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Rows {
        id: root; objectName: "root"
        rows: DelegateModel {
          model: root.list.words; delegate: Item { height: 20 }
          items.includeByDefault: root.on
        }
      }
      """
    When 100 milliseconds pass
    And the method "turnOn" of "root" is called
    And the method "add" of "root" is called
    And 100 milliseconds pass
    And the method "counts" of "root" is called
    Then the property "out" of "root" is "1 1 0 1"

  Scenario: A handler of a group's is told of the first rows and of one more
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Rows {
        id: root; objectName: "root"
        rows: DelegateModel {
          model: root.list.words; delegate: Item { height: 20 }
          items.onChanged: (removed, inserted) => root.calls += inserted.length
          items.onCountChanged: root.out += items.count + " "
        }
      }
      """
    When 100 milliseconds pass
    Then the property "calls" of "root" is 1
    And the property "out" of "root" is "2 "
    When the method "add" of "root" is called
    And 100 milliseconds pass
    Then the property "calls" of "root" is 2
    And the property "out" of "root" is "2 3 "
