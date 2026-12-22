# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://github.com/hal-c2/ljos-ui/issues/1628
# The Qt docs do not say what a parent inside the item itself does. Measured on Qt 6.12.1: it is
# refused with a warning, and the item stays where it was.

@qt-parity
Feature: An item cannot be put inside itself
  The items of a scene are a tree. A parent that is the item, or that
  is somewhere inside it, would close a ring; it is refused and
  `parent` reads the one the item has.

  Scenario Outline: A script gives an item <what> for its parent
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          outer.parent = <parent>
          seen = (outer.parent === root) + " " + root.children.length + " " + inner.children.length
        }
        Item {
          id: outer
          Item {
            id: middle
            Item { id: inner }
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "true 1 0"

    Examples:
      | what                  | parent |
      | itself                | outer  |
      | its own child         | middle |
      | an item deeper inside | inner  |

  Scenario: An item declares its own child for its parent
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        Component.onCompleted: seen = (outer.parent === root) + " " + (inner.parent === outer)
        Item {
          id: outer
          parent: inner
          Item { id: inner }
        }
      }
      """
    Then the property "seen" of "root" is "true true"

  Scenario: A bound parent that gives an item inside is refused, and the next one it gives is taken
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property Item wanted: root
        property string seen: ""
        function note() { seen += (outer.parent === root ? "root" : outer.parent === other ? "other" : "inner") + " " }
        function move() {
          wanted = inner
          note()
          wanted = other
          note()
        }
        Item { id: other }
        Item {
          id: outer
          parent: root.wanted
          Item { id: inner }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "root other "
