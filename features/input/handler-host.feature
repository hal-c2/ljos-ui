# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-pointerhandler.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-pointerhandler.html#target-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
# The Qt docs do not say what a handler does that a script puts in the `data` of an item. Every
# scenario was run on Qt.
# Verified on Qt 6.11.2 and 6.12.1

@qt-parity
Feature: A pointer handler acts on the item it was last put in the data of
  A handler that a script makes outside an item gets its `parent`, and a
  `target` nobody gave it, from the item whose `data` it is put in. Put in
  the `data` of another item, it goes along to that one, wherever it was
  made. `resources` only lists it.

  Scenario Outline: A <handler> made in <under>: <act>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        Item { id: a; objectName: "a" }
        Item { id: b; objectName: "b" }
        Pane { id: pane; contentItem: Item { objectName: "inside" } }
        Component { id: handlers; <handler> }
        function name(o) { return o ? o.objectName : "none" }
        function act() {
          const h = handlers.createObject(<under>)
          <act>
          seen = name(h.parent) + " " + name(h.target)
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | handler                      | under | act                            | seen          |
      | TapHandler {}                | null  | a.data.push(h)                 | a a           |
      | TapHandler {}                | null  | a.data.push(h); b.data.push(h) | b b           |
      | TapHandler {}                | a     | b.data.push(h)                 | b b           |
      | TapHandler {}                | null  | a.resources.push(h)            | none none     |
      | TapHandler {}                | null  | pane.contentData.push(h)       | inside inside |
      | DragHandler {}               | null  | a.data.push(h); b.data.push(h) | b b           |
      | DragHandler {}               | a     | b.data.push(h)                 | b b           |
      | DragHandler { target: null } | a     | b.data.push(h)                 | b none        |
      | WheelHandler {}              | null  | a.data.push(h); b.data.push(h) | b b           |
      | WheelHandler {}              | a     | b.data.push(h)                 | b b           |

  Scenario Outline: A <handler> held by an object that is no item has no parent and no target
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen: ""
        QtObject { id: holder; objectName: "holder"; property QtObject held: <handler> {} }
        Component { id: handlers; <handler> {} }
        Item { id: a; objectName: "a" }
        function name(o) { return o ? o.objectName : "none" }
        function hosts(h) { return name(h.parent) + " " + name(h.target) }
        function act() {
          const made = handlers.createObject(holder)
          seen = hosts(holder.held) + ", " + hosts(made)
          a.data.push(holder.held); a.data.push(made)
          seen += ", then " + hosts(holder.held) + ", " + hosts(made)
        }
      }
      """
    When the method "act" of "root" is called
    Then the property "seen" of "root" is "none none, none none, then a a, a a"

    Examples:
      | handler      |
      | PointHandler |
      | DragHandler  |
      | TapHandler   |
      | WheelHandler |

  Scenario Outline: A TapHandler moved from a to b by a script is tapped in b: a tap at <x>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        width: 200; height: 100
        property int taps: 0
        Item { id: a; width: 100; height: 100; TapHandler { id: h; onTapped: root.taps += 1 } }
        Item { id: b; x: 100; width: 100; height: 100 }
        function act() { b.data.push(h) }
      }
      """
    When the method "act" of "root" is called
    And the user presses the pointer at <x>, 50
    And the user releases the pointer at <x>, 50
    Then the property "taps" of "root" is <taps>

    Examples:
      | x   | taps |
      | 50  | 0    |
      | 150 | 1    |
