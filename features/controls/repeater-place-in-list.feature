# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html (itemAt)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html (itemAt)
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html
#   https://doc.qt.io/qt-6/qml-qt-labs-qmlmodels-delegatechooser.html
#   https://github.com/hal-c2/ljos-ui/issues/1756
# Verified on Qt 6.12.1 (qml6, offscreen).

Feature: Where the items a Repeater makes go among those of a menu or a container
  What a Repeater declared in a menu or a container makes are items of it, in
  the order of the Repeater's rows. In a menu they are where the Repeater
  stands among what is declared, whichever Repeater makes its items first.

  # Qt 6.12 puts the first item of a Repeater that had none last in the menu,
  # and one of a menu whose content item was replaced nowhere.
  @qt-diverges @api-QtQuick.Controls.Menu.itemAt
  Scenario Outline: Two Repeaters in a menu <where>, and row <first> comes first
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"
        property string items: ""
        ListModel { id: ones }
        ListModel { id: twos }
        Component { id: column; Column {} }
        Menu {
          id: m
          <before>
          Repeater { model: ones; MenuItem { text: name } }
          Repeater { model: twos; MenuItem { text: name } }
          MenuItem { text: "z" }
        }
        function append(name) { (name[0] === "1" ? ones : twos).append({ name }) }
        function clear() { ones.clear() }
        function look() { items = Array.from({ length: m.count }, (_, i) => m.itemAt(i).text).join(" ") }
        Component.onCompleted: { <content> }
      }
      """
    When the method "append" of "root" is called with "<first>"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "<one>"
    When the method "append" of "root" is called with "<second>"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "<both>"
    When the method "append" of "root" is called with "1b"
    And the method "append" of "root" is called with "2b"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "<more>"
    When the method "clear" of "root" is called
    And the method "append" of "root" is called with "1c"
    And the method "look" of "root" is called
    Then the property "items" of "root" is "<again>"

    Examples:
      | where                       | before                 | content                                   | first | second | one    | both      | more            | again        |
      | among items                 | MenuItem { text: "a" } |                                           | 1a    | 2a     | a 1a z | a 1a 2a z | a 1a 1b 2a 2b z | a 1c 2a 2b z |
      | among items                 | MenuItem { text: "a" } |                                           | 2a    | 1a     | a 2a z | a 1a 2a z | a 1a 1b 2a 2b z | a 1c 2a 2b z |
      | before all items            |                        |                                           | 1a    | 2a     | 1a z   | 1a 2a z   | 1a 1b 2a 2b z   | 1c 2a 2b z   |
      | before all items            |                        |                                           | 2a    | 1a     | 2a z   | 1a 2a z   | 1a 1b 2a 2b z   | 1c 2a 2b z   |
      | that shows them in a Column | MenuItem { text: "a" } | m.contentItem = column.createObject(null) | 1a    | 2a     | a 1a z | a 1a 2a z | a 1a 1b 2a 2b z | a 1c 2a 2b z |
      | that shows them in a Column | MenuItem { text: "a" } | m.contentItem = column.createObject(null) | 2a    | 1a     | a 2a z | a 1a 2a z | a 1a 1b 2a 2b z | a 1c 2a 2b z |

  @qt-parity @api-QtQuick.Controls.Menu.itemAt @api-QtQuick.Controls.Container.itemAt @api-Qt.labs.qmlmodels.DelegateChooser
  Scenario Outline: A row that has no item leaves those of a <control> in the order of the rows
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      import Qt.labs.qmlmodels
      Item {
        objectName: "root"
        property string items: ""
        <control> {
          id: host
          <item> { text: "a" }
          Repeater {
            model: ListModel {
              ListElement { kind: "item"; name: "0" } ListElement { kind: "none"; name: "1" }
              ListElement { kind: "item"; name: "2" } ListElement { kind: "item"; name: "3" }
            }
            DelegateChooser { role: "kind"; DelegateChoice { roleValue: "item"; <item> { text: name } } }
          }
          <item> { text: "z" }
        }
        function look() { items = Array.from({ length: host.count }, (_, i) => host.itemAt(i).text).join(" ") }
      }
      """
    When the method "look" of "root" is called
    Then the property "items" of "root" is "a 0 2 3 z"

    Examples:
      | control | item      |
      | Menu    | MenuItem  |
      | TabBar  | TabButton |
