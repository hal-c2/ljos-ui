# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-container.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html#addItem-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html#addItem-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html#push-method
#   https://github.com/hal-c2/ljos-ui/issues/1675
# The Qt docs do not say what a control does with an item it is inside. Measured on Qt 6.12.1:
# the item stays where it was, with a warning, and whatever else is given is taken.

@qt-parity
Feature: A control that holds items is not given one it is inside
  The items of a scene are a tree. A control that takes items in makes
  them its children, which one that the control is inside cannot be.

  Scenario Outline: A script gives a container an item it is inside: <write>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = (outer.parent === root) + " " + (bar.parent === outer) + " " + (other.parent === bar.contentItem)
        }
        Item { id: other }
        Item {
          id: outer
          Container {
            id: bar
            contentItem: Row {}
            Item {}
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | write                                  | seen            |
      | bar.contentData.push(outer)            | true true false |
      | bar.contentData.push(bar)              | true true false |
      | bar.contentData.push(outer, other)     | true true true  |
      | bar.contentData = [outer, other]       | true true true  |
      | bar.contentChildren.push(outer)        | true true false |
      | bar.contentChildren.push(outer, other) | true true true  |
      | bar.addItem(outer)                     | true true false |
      | bar.addItem(bar)                       | true true false |
      | bar.insertItem(0, outer)               | true true false |

  @qt-diverges
  # Qt counts and lists the item, though it is not in the container: `itemAt` gives one that is
  # laid out nowhere, and a page indicator has a dot for a page that cannot be shown.
  Scenario Outline: A container does not count an item it is inside: <write>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = bar.count + " " + bar.contentData.length + " " + bar.contentChildren.length
        }
        Item { id: other }
        Item {
          id: outer
          Container {
            id: bar
            contentItem: Row {}
            Item {}
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | write                                  | seen  |
      | bar.contentData.push(outer)            | 1 1 1 |
      | bar.contentData.push(bar)              | 1 1 1 |
      | bar.contentData.push(outer, other)     | 2 2 2 |
      | bar.contentData = [outer, other]       | 2 1 2 |
      | bar.contentChildren.push(outer)        | 1 1 1 |
      | bar.contentChildren.push(outer, other) | 2 2 2 |
      | bar.addItem(outer)                     | 1 1 1 |
      | bar.addItem(bar)                       | 1 1 1 |
      | bar.insertItem(0, outer)               | 1 1 1 |

  @qt-diverges
  # Qt counts the item here too.
  Scenario Outline: A <kind> made inside an item it is given does not count it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          const bar = made.createObject(inner, {contentData: [outer, other]})
          seen = bar.count + " " + bar.contentData.length + " " + bar.contentChildren.length + " "
            + (outer.parent === root) + " " + (other.parent !== root)
        }
        Component { id: made; <kind> { <own> } }
        Item { id: other }
        Item {
          id: outer
          Item { id: inner }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "1 1 1 true true"

    Examples:
      | kind      | own                 |
      | Container | contentItem: Row {} |
      | SwipeView |                     |

  Scenario Outline: A <kind> is given an item it is inside, which stays where it is
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = (outer.parent === root) + " " + root.children.length
        }
        MenuBarItem {
          id: outer
          <kind> {
            id: control
            <own>
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "true 1"

    Examples:
      | kind            | own                  | write                               |
      | MenuBar         | Menu {}              | control.addItem(outer)              |
      | MenuBar         | Menu {}              | control.contentChildren.push(outer) |
      | DialogButtonBox | Button {}            | control.addItem(outer)              |
      | DialogButtonBox | Button {}            | control.contentChildren.push(outer) |
      | StackView       | initialItem: Item {} | control.push(outer)                 |
      | StackView       | initialItem: Item {} | control.replace(outer)              |

  @qt-diverges
  # Qt counts the item, and makes a stack's current page one the stack is inside.
  Scenario Outline: A <kind> does not count an item it is inside: <write>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = control.<counted> + " " + (control.<shown> === outer)
        }
        MenuBarItem {
          id: outer
          <kind> {
            id: control
            <own>
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "1 false"

    Examples:
      | kind            | own                  | write                                | counted | shown       |
      | MenuBar         | Menu {}              | control.addItem(outer)               | count   | itemAt(1)   |
      | DialogButtonBox | Button {}            | control.addItem(outer)               | count   | itemAt(1)   |
      | Menu            | MenuItem {}          | control.addItem(control.contentItem) | count   | itemAt(1)   |
      | StackView       | initialItem: Item {} | control.push(outer)                  | depth   | currentItem |
      | StackView       | initialItem: Item {} | control.push(outer, {opacity: 0.5})  | depth   | currentItem |
      | StackView       | initialItem: Item {} | control.replace(outer)               | depth   | currentItem |

  @qt-diverges
  # In Qt the page left out is the one on top.
  Scenario: The properties given with a page that is left out are not another page's
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          stack.push([page, outer, {opacity: 0.5}])
          seen = stack.depth + " " + (stack.currentItem === page) + " " + page.opacity + " " + outer.opacity
        }
        Item { id: page }
        Item {
          id: outer
          StackView {
            id: stack
            initialItem: Item {}
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "2 true 1 1"

  @qt-diverges
  # In Qt the pop drops the page on top and makes the one around the view current.
  Scenario: A page the view was put inside before it was loaded leaves the stack alone
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          stack.push([outer, top])
          stack.parent = outer
          stack.pop(StackView.Immediate)
          seen = stack.depth + " " + (stack.currentItem === top) + " " + (outer.parent === root) + " " + outer.visible
        }
        Item { id: outer }
        Item { id: top }
        StackView { id: stack; initialItem: Item {} }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "2 true true true"
    And the log has a warning matching "Cannot set parent: .*"
