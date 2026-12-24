# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#item-prop
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#sourceComponent-prop
# Verified on Qt 6.11.2 (qml6, offscreen), and on 6.12.1.

@qt-parity
Feature: A Loader that switches what it loads goes from one item to the next
  A Loader given another component destroys its item and makes the next one. Its item changes
  once, from the old item to the new one: it does not tell of an empty item in between, though
  what reads the item while the next one is being made reads null.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property string log: ""
        Component { id: a; Item { objectName: "a"; Component.onDestruction: root.log += "-a;" } }
        Component { id: b
          Item { objectName: "b"
            Component.onCompleted: root.log += "+b(" + (l.item ? l.item.objectName : "null") + ");" } }
        Loader { id: l; sourceComponent: a
          onLoaded: root.log += "loaded;"
          onItemChanged: root.log += "item=" + (item ? item.objectName : "null") + ";"
          onStatusChanged: root.log += "status=" + status + ";" }
        function swap() { log = ""; l.sourceComponent = b }
        property string on: ""; property string seen: ""
        Loader { id: turning
          function turn(at) { if (root.on === at) { root.on = ""; sourceComponent = b } }
          onItemChanged: turn("item")
          onStatusChanged: turn("status") }
        function turnAt(at, what) { on = at; if (what === "missing") turning.source = "Missing.qml"; else turning.sourceComponent = a }
        function say() { seen = turning.status + " " + turning.item.objectName + " " + turning.progress }
      }
      """

  Scenario: The item changes once, straight to the new one
    When the method "swap" of "root" is called
    Then the property "log" of "root" is "-a;+b(null);item=b;loaded;"

  Scenario Outline: What a handler loads as the <on> of <what> is told is what the Loader ends with
    When the method "turnAt" of "root" is called with "<on>", "<loads>"
    And 50 milliseconds pass
    And the method "say" of "root" is called
    Then the property "seen" of "root" is "1 b 1"

    Examples:
      | on     | what           | loads   |
      | item   | an item        | a       |
      | status | an item        | a       |
      | status | a missing file | missing |

  # qml6 tells no change of status here: it leaves the Loader Ready with no item.
  @qt-diverges
  Scenario: What a handler loads as a component is refused is what the Loader ends with
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "refusal"
        property string seen: ""
        Component { id: page; Item { property Component own: Component { Item { objectName: "own" } } } }
        Component { id: first; Item { objectName: "first" } }
        Component { id: next; Item { objectName: "next" } }
        Loader { id: holder; sourceComponent: page }
        Loader { id: l; sourceComponent: first; onStatusChanged: if (status === Loader.Null) sourceComponent = next }
        function refuse() { const c = holder.item.own; holder.active = false; l.sourceComponent = c
          seen = l.status + " " + l.item.objectName + " " + l.progress }
      }
      """
    When the method "refuse" of "refusal" is called
    Then the property "seen" of "refusal" is "1 next 1"
