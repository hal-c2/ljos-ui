# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html (contentModel, itemAt)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#contentItem-prop
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://github.com/hal-c2/ljos-ui/issues/1756
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: The items a Repeater makes in a menu whose content item was replaced
  What a Repeater declared in a menu makes are items of the menu, where the
  Repeater stands among them. Another content item changes neither the items
  nor their order, and has none of them made again.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        property string items: ""; property int made: 0
        Component { id: list; ListView { implicitHeight: 200; implicitWidth: 90; model: m.contentModel } }
        Component { id: column; Column {} }
        Component { id: extra; MenuItem { text: "new" } }
        ListModel { id: rows; ListElement { name: "r" } }
        Menu {
          id: m
          MenuItem { text: "a" }
          Repeater { model: rows; MenuItem { text: model.name; Component.onCompleted: root.made++ } }
          MenuItem { text: "b" }
        }
        function openWith(kind) { give(kind); m.open() }
        function give(kind) { m.contentItem = (kind === "list" ? list : column).createObject(root) }
        function append(name) { rows.append({ name }) }
        function clear() { rows.clear() }
        function add() { m.addItem(extra.createObject(root)) }
        function look() { items = Array.from({ length: m.count }, (_, i) => m.itemAt(i).text).join(",") }
      }
      """

  @qt-parity @api-QtQuick.Controls.Menu.itemAt
  Scenario Outline: A <then> that replaces a <first> leaves the items in their order
    When the method "openWith" of "root" is called with "<first>"
    And 100 milliseconds pass
    And the method "add" of "root" is called
    And the method "give" of "root" is called with "<then>"
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "items" of "root" is "a,r,b,new"
    And the property "made" of "root" is 1

    Examples:
      | first  | then   |
      | list   | list   |
      | list   | column |
      | column | list   |
      | column | column |

  # Qt 6.12 puts what the Repeater makes from then on last, and warns.
  @qt-diverges
  Scenario Outline: What a Repeater makes after a <then> replaced a <first> is where the Repeater stands
    When the method "openWith" of "root" is called with "<first>"
    And 100 milliseconds pass
    And the method "add" of "root" is called
    And the method "give" of "root" is called with "<then>"
    And 100 milliseconds pass
    And the method "append" of "root" is called with "s"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "a,r,s,b,new"
    When the method "clear" of "root" is called
    And the method "append" of "root" is called with "t"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "a,t,b,new"

    Examples:
      | first  | then   |
      | list   | list   |
      | list   | column |
      | column | list   |
      | column | column |
