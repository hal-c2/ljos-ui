# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html#currentIndex-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html#moveItem-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html#removeItem-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.Container.currentIndex @api-QtQuick.Controls.Container.currentItem
Feature: What a container tells of its current item when items move or leave
  The current item stays current wherever it goes. Its new index is told once, with the item
  that is there by then, and an item that was never the current one is not told of.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 400
        property string told; property string last; property string seen; property Item box: plain
        function name(item) { if (item !== last) { told += `now ${item};`; last = item } }
        function look() { seen = `${box.currentIndex} ${box.currentItem.objectName} ${box.contentItem.currentIndex}` }
        function act(container, method, ...args) {
          box = { plain, tabs, pages }[container]; box.currentIndex = 1; plain.contentItem.currentIndex = 1; told = ""; last = "b"
          box[method](...(method === "removeItem" ? [box.itemAt(args[0])] : args)); look()
        }
        Container { id: plain; width: 200; height: 30; contentItem: ListView { model: plain.contentModel }
          Item { objectName: "a" } Item { objectName: "b" } Item { objectName: "c" } Item { objectName: "d" } }
        TabBar { id: tabs
          TabButton { objectName: "a" } TabButton { objectName: "b" } TabButton { objectName: "c" } TabButton { objectName: "d" } }
        SwipeView { id: pages; width: 100; height: 100
          Item { objectName: "a" } Item { objectName: "b" } Item { objectName: "c" } Item { objectName: "d" } }
        Connections { target: root.box
          function onCurrentIndexChanged() { root.told += `${root.box.currentIndex} ${root.box.currentItem.objectName};` }
          function onCurrentItemChanged() { root.name(root.box.currentItem?.objectName ?? "none") } }
      }
      """

  @api-QtQuick.Controls.Container.moveItem
  Scenario Outline: The current item of <container> stays current when an item is moved from <from> to <to>
    When 50 milliseconds pass
    And the method "act" of "root" is called with "<container>", "moveItem", <from>, <to>
    Then the property "told" of "root" is "<told>"
    When 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<index> b <index>"
    And the property "told" of "root" is "<told>"
    And the log has no warnings

    Examples:
      | container | from | to | index | told |
      | tabs      | 1    | 3  | 3     | 3 b; |
      | pages     | 1    | 3  | 3     | 3 b; |
      | plain     | 1    | 3  | 3     | 3 b; |
      | tabs      | 1    | 0  | 0     | 0 b; |
      | pages     | 1    | 0  | 0     | 0 b; |
      | plain     | 1    | 0  | 0     | 0 b; |
      | tabs      | 0    | 3  | 0     | 0 b; |
      | pages     | 0    | 3  | 0     | 0 b; |
      | plain     | 0    | 3  | 0     | 0 b; |
      | tabs      | 3    | 0  | 2     | 2 b; |
      | pages     | 3    | 0  | 2     | 2 b; |
      | plain     | 3    | 0  | 2     | 2 b; |
      | tabs      | 2    | 3  | 1     |      |
      | pages     | 2    | 3  | 1     |      |
      | plain     | 2    | 3  | 1     |      |

  @api-QtQuick.Controls.Container.removeItem
  Scenario Outline: What is current in <container> when the item at <at> is removed
    When 50 milliseconds pass
    And the method "act" of "root" is called with "<container>", "removeItem", <at>
    Then the property "told" of "root" is "<told>"
    When 50 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the property "told" of "root" is "<told>"
    And the log has no warnings

    Examples:
      | container | at | seen  | told       |
      | tabs      | 0  | 0 b 0 | 0 b;       |
      | pages     | 0  | 0 b 0 | 0 b;       |
      | plain     | 0  | 0 b 0 | 0 b;       |
      | tabs      | 1  | 0 a 0 | 0 a;now a; |
      | pages     | 1  | 0 a 0 | 0 a;now a; |
      | plain     | 1  | 0 a 1 | 0 a;now a; |
      | tabs      | 3  | 1 b 1 |            |
      | pages     | 3  | 1 b 1 |            |
      | plain     | 3  | 1 b 1 |            |
