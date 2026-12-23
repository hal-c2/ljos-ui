# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html#contentChildren-prop
#   https://github.com/hal-c2/ljos-ui/issues/1628
#   https://github.com/hal-c2/ljos-ui/issues/1675
# The Qt docs do not say what a parent inside the item itself does. Measured on Qt 6.12.1: it is
# refused with a warning, and the item stays where it was, however it is given: as a parent, or
# as an entry of a list of children. What else such a list holds goes in all the same.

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

  Scenario Outline: A script gives an item inside another that other item: <write>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = (outer.parent === root) + " " + (other.parent === inner) + " "
            + root.children.length + " " + inner.children.length
        }
        Component { id: made; Item {} }
        Item { id: other }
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
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | write                                         | seen           |
      | inner.children.push(outer)                    | true false 2 0 |
      | inner.data.push(outer)                        | true false 2 0 |
      | outer.children.push(outer)                    | true false 2 0 |
      | outer.data.push(outer)                        | true false 2 0 |
      | inner.children.push(outer, other)             | true true 1 1  |
      | inner.children = [outer, other]               | true true 1 1  |
      | inner.data = [outer, other]                   | true true 1 1  |
      | made.createObject(inner, {children: [outer]}) | true false 2 1 |
      | made.createObject(inner, {data: [outer]})     | true false 2 1 |

  Scenario Outline: The resources of an item may list one it is inside, which stays where it is: <write>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          <write>
          seen = inner.resources.length + " " + (inner.resources[0] === outer) + " "
            + (outer.parent === root) + " " + root.children.length + " " + inner.children.length
        }
        Item {
          id: outer
          Item { id: inner }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "1 true true 1 0"

    Examples:
      | write                       |
      | inner.resources.push(outer) |
      | inner.resources = [outer]   |

  Scenario: Pushing several items tells how many the list has with the refused ones left out
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          const given = inner.children.push(outer, one, two)
          seen = given + " " + (inner.children[0] === one) + " " + (inner.children[1] === two)
        }
        Item { id: one }
        Item { id: two }
        Item {
          id: outer
          Item { id: inner }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "2 true true"

  Scenario Outline: The push of an array, over the <list> of an item, throws at a refused item and leaves the list
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function move() {
          let threw = false
          try {
            Array.prototype.push.call(inner.<list>, outer, other)
          } catch (e) {
            threw = e instanceof TypeError
          }
          seen = threw + " " + inner.<list>.length + " " + (inner.<list>[0] === own) + " "
            + (outer.parent === root) + " " + (other.parent === root)
        }
        Item { id: other }
        Item {
          id: outer
          Item {
            id: inner
            Item { id: own }
          }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "true 1 true true true"

    Examples:
      | list     |
      | children |
      | data     |

  Scenario Outline: <what> gives an item inside another that other item
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property bool on: false
        property string seen: ""
        function move() {
          on = true
          seen = (outer.parent === root) + " " + (other.parent === inner) + " " + inner.children.length
        }
        Item { id: other }
        Item {
          id: outer
          Item {
            id: middle
            Item { id: inner<own> }
          }
        }
        <given>
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "true true 1"

    Examples:
      | what              | own                                       | given                                                                               |
      | A state           |                                           | states: State { when: root.on; PropertyChanges { inner.children: [outer, other] } } |
      | A Binding         |                                           | Binding { when: root.on; inner.children: [outer, other] }                           |
      | A list it follows | ; children: root.on ? [outer, other] : [] |                                                                                     |

  Scenario Outline: A script gives a control that holds others itself: <write>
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
          seen = (pane.parent === root) + " " + (flick.parent === root) + " " + root.children.length
            + " " + pane.contentItem.children.length + " " + flick.contentItem.children.length
        }
        Pane {
          id: pane
          Item { id: inPane }
        }
        Flickable {
          id: flick
          Item { id: inFlick }
        }
      }
      """
    When the method "move" of "root" is called
    Then the property "seen" of "root" is "true true 2 1 1"

    Examples:
      | write                               |
      | pane.contentChildren.push(pane)     |
      | pane.contentData.push(pane)         |
      | inPane.children.push(pane)          |
      | flick.flickableChildren.push(flick) |
      | flick.flickableData.push(flick)     |

  Scenario: A child of a row being laid out gives the row itself for a parent
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 100; height: 100
        property string seen: ""
        function lay() {
          first.width = 13
          row.forceLayout()
          seen = (row.parent === root) + " " + second.x
        }
        Row {
          id: row
          Item { id: first; width: 10; height: 10 }
          Item {
            id: second
            width: 10; height: 10
            onXChanged: row.parent = second
          }
        }
      }
      """
    When the method "lay" of "root" is called
    Then the property "seen" of "root" is "true 13"
