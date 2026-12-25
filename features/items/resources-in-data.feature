# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#resources-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#children-prop
#   https://github.com/hal-c2/ljos-ui/issues/1821
# The Qt docs do not say what a script that changes `resources` does to `data`, or to an item
# it puts there. Every scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: What is given to resources is in data too
  `data` is the resources and the children of an item together, whoever
  put them there. An item among the resources is no child: it keeps the
  parent it has, and is in `data` twice when it is a child as well.
  `names` sorts: Qt lists an item's resources before its children, and
  Ljós keeps the order they came in.

  Background:
    Given the file "Shelf.qml":
      """qml
      import QtQuick
      Item {
        id: shelf
        property string seen: ""
        property alias box: box
        property alias other: other
        property alias a: a; property alias t: t
        property alias p: p; property alias u: u
        function names(l) { return Array.from(l, i => i.objectName).sort().join("") || "-" }
        function look() {
          seen = [box.resources, box.children, box.data].map(names).join(" ")
            + " " + (p.parent === box ? "box" : p.parent === other ? "other" : p.parent)
        }
        Item {
          id: box
          Item { id: a; objectName: "a" }
          Timer { id: t; objectName: "t" }
        }
        Item {
          id: other
          Item { id: p; objectName: "p" }
          Timer { id: u; objectName: "u" }
        }
      }
      """

  Scenario Outline: <act> leaves <resources>, <children> and <data>
    Given the QML:
      """qml
      import QtQuick
      Shelf {
        id: root
        objectName: "root"
        function act() { <act>; look() }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "<resources> <children> <data> <parent>"
    And the log has <warnings> warnings matching "QML Item: List didn't append all objects"

    Examples: Given to the resources
      | act                                         | resources | children | data | parent | warnings |
      | look()                                      | t         | a        | at   | other  | 0        |
      | box.resources.push(u)                       | tu        | a        | atu  | other  | 0        |
      | box.resources.push(p)                       | pt        | a        | apt  | other  | 0        |
      | box.resources.push(p, u)                    | ptu       | a        | aptu | other  | 0        |
      | box.resources.push(t)                       | t         | a        | at   | other  | 1        |
      | box.resources.push(t, u)                    | tu        | a        | atu  | other  | 1        |
      | box.resources.push(a)                       | at        | a        | aat  | other  | 0        |
      | box.resources = [u, p]                      | pu        | a        | apu  | other  | 0        |
      | box.data.push(u)                            | tu        | a        | atu  | other  | 0        |

    Examples: An item among the resources that becomes a child, or was one
      | act                                         | resources | children | data | parent | warnings |
      | box.resources.push(p); box.children.push(p) | pt        | ap       | appt | box    | 0        |
      | box.resources.push(p); box.data.push(p)     | pt        | ap       | appt | box    | 0        |
      | box.resources.push(p); p.parent = box       | pt        | ap       | appt | box    | 0        |
      | box.resources.push(p); p.parent = null      | pt        | a        | apt  | null   | 0        |
      | box.resources.push(a); a.parent = null      | at        | -        | at   | other  | 0        |
      | box.resources.push(a); a.parent = other     | at        | -        | at   | other  | 0        |

    Examples: Taken out
      | act                                                | resources | children | data | parent | warnings |
      | box.resources.pop()                                | -         | a        | a    | other  | 0        |
      | box.resources.length = 0                           | -         | a        | a    | other  | 0        |
      | box.resources = []                                 | -         | a        | a    | other  | 0        |
      | box.resources.push(p); box.resources.pop()         | t         | a        | at   | other  | 0        |
      | box.resources.push(p, u); box.resources.length = 1 | t         | a        | at   | other  | 0        |
      | box.resources.push(a); box.resources.pop()         | t         | a        | at   | other  | 0        |
      | box.resources.push(p); box.data.length = 0         | -         | -        | -    | other  | 0        |
      | box.resources.push(a); box.data.length = 0         | -         | -        | -    | other  | 0        |
      | box.resources.push(p); box.children.length = 0     | pt        | -        | pt   | other  | 0        |

  Scenario: An item declared among the resources is in data and has no parent
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        function act() {
          seen = box.resources.length + " " + box.children.length + " " + box.data.length
            + " " + i.parent
        }
        Item {
          id: box
          resources: [Timer {}, Item { id: i }]
          Item {}
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "2 1 3 null"

  Scenario: A destroyed object that was given to the resources leaves both
    Given the QML:
      """qml
      import QtQuick
      Shelf {
        id: root
        objectName: "root"
        function act() { box.resources.push(p, u); p.destroy(); u.destroy() }
        function count() { seen = box.resources.length + " " + box.data.length }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    And the method "count" of "root" is called
    Then the property "seen" of "root" is "1 2"

  Scenario: An item among the resources is not laid out, and data has no signal
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int counted: row.data.length
        function act() { row.resources.push(x) }
        Row {
          id: row
          objectName: "row"
          Item { width: 10; height: 10 }
        }
        Item { id: x; width: 20; height: 20 }
      }
      """
    When the method "act" of "root" is called
    And 10 milliseconds pass
    Then the property "counted" of "root" is 1
    And the property "width" of "row" is 10

  Scenario: A Repeater before an item that is only among the resources
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        function act() {
          box.resources.push(x)
          many.model = 2
          seen = Array.from(box.children, i => i.objectName).join(" ") + ", " + (x.parent === root)
        }
        Item {
          id: box
          Item { objectName: "first" }
          Repeater { id: many; objectName: "many"; Item { objectName: "row" + index } }
          Item { objectName: "last" }
        }
        Item { id: x; objectName: "x" }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "first row0 row1 many last, true"
