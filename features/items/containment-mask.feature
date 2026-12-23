# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#containmentMask-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#contains-method
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#childAt-method
#   https://doc.qt.io/qt-6/qml-qtquick-shapes-shape.html#containsMode-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Item.containmentMask
Feature: An item's containment mask says which points are in it
  An item is its rectangle unless its containmentMask says otherwise: another
  item, or an object with a `contains` function that takes a point and
  returns a bool. Item.contains and Item.childAt answer by it, inside the
  item's bounds and beyond them. What it does for the pointer is in
  input/containment-mask.feature.

  Rule: Another item as the mask

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          width: 200; height: 200
          property bool hit: false
          property string child: ""
          property int changes: 0
          function probe(x, y) {
            hit = area.contains(Qt.point(x, y))
            const c = root.childAt(area.x + x, area.y + y)
            child = c === null ? "null" : c.objectName
          }
          Item {
            id: area
            objectName: "area"
            x: 100; y: 100; width: 40; height: 40
            containmentMask: mask
            onContainmentMaskChanged: root.changes += 1
          }
          Item { x: 7; y: 7; Item { id: mask; objectName: "mask"; x: -10; y: 10; width: 30; height: 20 } }
          function wear(which) { area.containmentMask = ({ none: null, self: area, mask: mask })[which] }
          function lose() { mask.destroy() }
          Component.onCompleted: changes = 0
        }
        """

    # The mask lies in the masked item's coordinates wherever its own parent
    # is.
    Scenario Outline: The points of the mask's rectangle are in the item, whatever the mask's parent
      When the method "probe" of "root" is called with <x>, <y>
      Then the property "hit" of "root" is <in>
      And the property "child" of "root" is "<child>"

      Examples:
        | x   | y  | in    | child |
        | 5   | 15 | true  | area  |
        | 0   | 10 | true  | area  |
        | 5   | 9  | false | null  |
        | 19  | 15 | true  | area  |
        | 20  | 15 | false | null  |
        | 5   | 30 | false | null  |
        | -10 | 15 | true  | area  |
        | -11 | 15 | false | null  |

    Scenario Outline: The mask counts by its place and size alone
      When the property "<property>" of "mask" is set to <value>
      And the method "probe" of "root" is called with 5, 15
      Then the property "hit" of "root" is true
      When the method "probe" of "root" is called with 25, 15
      Then the property "hit" of "root" is false

      Examples:
        | property | value |
        | visible  | false |
        | enabled  | false |
        | rotation | 90    |
        | scale    | 3     |

    Scenario: The mask moves and grows
      When the property "x" of "mask" is set to 20
      And the method "probe" of "root" is called with 5, 15
      Then the property "hit" of "root" is false
      When the property "height" of "mask" is set to 100
      And the method "probe" of "root" is called with 30, 90
      Then the property "hit" of "root" is true
      And the property "changes" of "root" is 0

    Scenario: A mask of no size holds nothing
      When the property "width" of "mask" is set to 0
      And the method "probe" of "root" is called with 5, 15
      Then the property "hit" of "root" is false

    Scenario: With no mask the item is its rectangle again
      When the method "wear" of "root" is called with "none"
      And the method "probe" of "root" is called with 39, 0
      Then the property "hit" of "root" is true
      When the method "probe" of "root" is called with -10, 15
      Then the property "hit" of "root" is false
      And the property "changes" of "root" is 1

    Scenario: The same mask again changes nothing
      When the method "wear" of "root" is called with "mask"
      Then the property "changes" of "root" is 0

    Scenario: An item cannot be its own mask, and keeps the one it had
      When the method "wear" of "root" is called with "self"
      And the method "probe" of "root" is called with 39, 0
      Then the property "hit" of "root" is false
      When the method "wear" of "root" is called with "none"
      And the method "wear" of "root" is called with "self"
      Then the property "containmentMask" of "area" is null
      And the property "changes" of "root" is 1
      And the log has no warnings

    Scenario: A mask that is destroyed leaves the item its rectangle
      When the method "lose" of "root" is called
      And 50 milliseconds pass
      Then the property "containmentMask" of "area" is null
      When the method "probe" of "root" is called with 39, 0
      Then the property "hit" of "root" is true
      When the method "probe" of "root" is called with -10, 15
      Then the property "hit" of "root" is false

  Rule: Masks of masks, and shapes

    Scenario Outline: A mask that has a mask is where that one says
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool hit: false
          function probe(x, y) { hit = area.contains(Qt.point(x, y)) }
          Item { id: area; width: 40; height: 40; containmentMask: outer }
          Item { id: outer; x: 10; width: 10; height: 10; containmentMask: inner }
          Item { id: inner; x: 5; y: 5; width: 20; height: 20 }
        }
        """
      When the method "probe" of "root" is called with <x>, <y>
      Then the property "hit" of "root" is <in>

      Examples:
        | x  | y  | in    |
        | 12 | 2  | false |
        | 16 | 6  | true  |
        | 34 | 24 | true  |
        | 35 | 24 | false |

    Scenario Outline: A Shape that takes points by its fill masks by its paths
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Item {
          id: root
          objectName: "root"
          property bool hit: false
          function probe(x, y) { hit = area.contains(Qt.point(x, y)) }
          Item { id: area; width: 90; height: 100; containmentMask: shape }
          Shape {
            id: shape
            containsMode: Shape.FillContains
            ShapePath {
              startX: 0; startY: 0
              PathLine { x: 80; y: 0 }
              PathLine { x: 0; y: 80 }
              PathLine { x: 0; y: 0 }
            }
          }
        }
        """
      When the method "probe" of "root" is called with <x>, <y>
      Then the property "hit" of "root" is <in>

      Examples:
        | x  | y  | in    |
        | 10 | 10 | true  |
        | 30 | 40 | true  |
        | 60 | 60 | false |

    # Two items can be made each other's mask; what such a pair holds means
    # nothing, on Qt too, but asking must come to an end.
    @ljos-only
    Scenario: Two items that are each other's mask still answer
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int asked: 0
          function probe() { a.contains(Qt.point(5, 5)); asked += 1 }
          Item { id: a; width: 10; height: 10; containmentMask: b }
          Item { id: b; width: 10; height: 10; containmentMask: a }
        }
        """
      When the method "probe" of "root" is called
      Then the property "asked" of "root" is 1

  Rule: An object with a contains function as the mask

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool hit: false
          property int changes: 0
          function probe(x, y) { hit = area.contains(Qt.point(x, y)) }
          property QtObject round: QtObject {
            property real reach: 10
            property point asked
            function contains(p: point): bool { asked = p; return Math.hypot(p.x - 20, p.y - 20) < reach }
          }
          property QtObject thrower: QtObject { function contains(p: point): bool { throw new Error("no idea") } }
          property QtObject mute: QtObject { property int contains: 3 }
          property QtObject two: QtObject { function contains(p: point, q: int): bool { return true } }
          property QtObject bare: QtObject { function contains(p) { return p.x < 5 } }
          Item {
            id: area
            width: 40; height: 40; containmentMask: root.round
            onContainmentMaskChanged: root.changes += 1
          }
          Component.onCompleted: changes = 0
          function wearThe(name) { area.containmentMask = root[name] }
          function wears(name) { hit = area.containmentMask === root[name] }
        }
        """

    Scenario Outline: The function is asked about the point in the item's coordinates
      When the method "probe" of "root" is called with <x>, <y>
      Then the property "hit" of "root" is <in>
      And the property "round.asked.x" of "root" is <x>
      And the property "round.asked.y" of "root" is <y>

      Examples:
        | x  | y  | in    |
        | 20 | 20 | true  |
        | 27 | 27 | true  |
        | 30 | 20 | false |
        | 1  | 1  | false |
        | 90 | 20 | false |

    Scenario: What the function reads may change
      When the property "round.reach" of "root" is set to 100
      And the method "probe" of "root" is called with 90, 20
      Then the property "hit" of "root" is true

    Scenario: A function that throws holds nothing, and the log says why
      When the method "wearThe" of "root" is called with "thrower"
      And the method "probe" of "root" is called with 20, 20
      Then the property "hit" of "root" is false
      And the log has a warning matching "no idea"

    Scenario Outline: An object that cannot be asked is not taken as the mask
      When the method "wearThe" of "root" is called with "<mask>"
      Then the log has a warning matching "Object set as mask does not have an invokable contains method, ignoring it"
      And the property "changes" of "root" is 0
      When the method "wears" of "root" is called with "round"
      Then the property "hit" of "root" is true

      Examples:
        | mask |
        | mute |
        | two  |

    # Qt takes only a function declared to take a `point`, and believes only
    # one declared to return a `bool`. Ljós asks one that declares neither
    # too: the mask it was meant to be is better than none.
    @qt-diverges
    Scenario Outline: A function that declares no types is asked too
      When the method "wearThe" of "root" is called with "bare"
      And the method "probe" of "root" is called with <x>, 20
      Then the property "hit" of "root" is <in>
      And the log has no warnings

      Examples:
        | x | in    |
        | 4 | true  |
        | 6 | false |
