# Sources:
#   docs/ARCHITECTURE.md (section 5.4, the amendment for shipped files)
#   docs/research/13-aot-spike.md
# Compiling a file's bindings and handlers to Rust ahead of time is Ljós's
# own: Qt has nothing to compare it with. What the file does is the same
# either way, and that is what these scenarios hold it to.

@ljos-only
Feature: Files compiled ahead of time
  An application may have the bindings and handlers of the files it ships
  compiled to native code when it is built. Such a file behaves exactly as
  it would run dynamically: the same values, the same signals in the same
  order, the same at creation. A file that is not the one the code was made
  from, because it was edited while the application runs, runs dynamically,
  and so does any expression the compiler could not type from the file's
  declarations.

  Scenario Outline: A compiled file gives the values and signal order it gives dynamically (cross-check <check>)
    Given the files are compiled ahead of time
    And the compiled code cross-check is <check>
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          property int count: 0
          property real half: count / 2
          property string label: "n=" + count
          property string order: ""
          signal ping(int n)
          onPing: (n) => { order = order + "p" + n }
          onCountChanged: {
              order = order + "c"
              ping(count)
              order = order + "e"
          }
      }
      """
    When the property "count" of "root" is set to 3
    And the property "count" of "root" is set to 4
    Then the property "half" of "root" is 2
    And the property "label" of "root" is "n=4"
    And the property "order" of "root" is "cp3ecp4e"
    And the file "Scenario.qml" ran compiled code
    And the log has no warning matching "compiled code and the dynamic tiers differ"

    Examples:
      | check |
      | on    |
      | off   |

  Scenario: Changes made while a file is created are the same compiled
    Given the files are compiled ahead of time
    And the compiled code cross-check is off
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          property int count: 2
          property int doubled: count * 2
          property string order: ""
          onDoubledChanged: order = order + "d" + doubled
          Component.onCompleted: {
              order = order + "c"
              count = 5
          }
      }
      """
    Then the property "doubled" of "root" is 10
    And the property "order" of "root" is "d4cd10"
    And the file "Scenario.qml" ran compiled code

  Scenario: An expression the compiler cannot type runs dynamically
    Given the files are compiled ahead of time
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          property var items: [1, 2, 3]
          property int size: items.length
          property int twice: size * 2
          function grow() { items = [1, 2, 3, 4] }
      }
      """
    When the method "grow" of "root" is called
    Then the property "size" of "root" is 4
    And the property "twice" of "root" is 8
    And the file "Scenario.qml" ran compiled code

  # A property only its making writes holds one value for the object's life,
  # so no tier has anything to follow: compiled code and the script agree.
  Scenario: A read-only constant needs no following, and a writable property read alike does
    Given the files are compiled ahead of time
    And the compiled code cross-check is on
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          width: 100
          readonly property int minimumWidth: 208
          property int gap: 208
          property real fromConstant: Math.min(0, root.width - root.minimumWidth)
          property real fromWritable: Math.min(0, root.width - root.gap)
      }
      """
    Then the property "fromConstant" of "root" is -108
    And the property "fromWritable" of "root" is -108
    When the property "gap" of "root" is set to 50
    Then the property "fromWritable" of "root" is 0
    When the property "width" of "root" is set to 150
    Then the property "fromConstant" of "root" is -58
    And the file "Scenario.qml" ran compiled code
    And the log has no warning matching "compiled code and the dynamic tiers differ"

  Scenario: A signal argument is what the signal declares, compiled as dynamically
    Given the files are compiled ahead of time
    And the compiled code cross-check is on
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          property real r: 0
          property string order: ""
          signal ping(int n)
          onPing: (n) => { order = order + "p" + n }
          onRChanged: ping(r)
      }
      """
    When the property "r" of "root" is set to 2.5
    Then the property "order" of "root" is "p2"
    And the file "Scenario.qml" ran compiled code
    And the log has no warning matching "compiled code and the dynamic tiers differ"

  Scenario: A variable declared in a switch case is the cases' after it
    Given the files are compiled ahead of time
    And the compiled code cross-check is on
    And the QML:
      """qml
      import QtQuick
      Item {
          id: root
          objectName: "root"
          property int start: 0
          property string order: ""
          signal ping(int n)
          onPing: (n) => {
              switch (n) {
              case 1: let s = "a"
              case 2: s = s + "b"; order = s
              }
          }
          onStartChanged: ping(start)
      }
      """
    When the property "start" of "root" is set to 1
    Then the property "order" of "root" is "ab"
    And the file "Scenario.qml" ran compiled code
    And the log has no warning matching "compiled code and the dynamic tiers differ"

  Scenario: The check says which expressions run dynamically, and why
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          property var items: [1, 2, 3]
          property int size: items.length
          property int first: { try { return items[0] } catch (e) { return 0 } }
      }
      """
    When the files are checked with statistics
    Then the check reports the lines:
      """
      compiled ahead of time  1 of 2 (50.0%)
      """
    And the check reports the lines:
      """
      Main.qml:5:31: runs dynamically: statement: try
      """

  Scenario: What Ljós.Core gives in place of Qt's members runs in tier 1 as they do
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
          property point p: point(1, 2)
          property size s: size(3, 4)
          property rect r: rect(1, 2, 3, 4)
          property color c: rgba(1, 0, 0, 1)
          property color h: hsla(0.5, 1, 0.5, 1)
          property vector3d v: vector3d(1, 2, 3)
      }
      """
    When the files are checked with statistics
    Then the check reports the lines:
      """
      all        6 of 6 tier 1 (100.0%)
      """

  Scenario: Ljós.Core imported under a name runs in tier 1 as the bare names do
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core as Core
      Item {
          property point p: Core.point(1, 2)
          property size s: Core.size(3, 4)
          property rect r: Core.rect(1, 2, 3, 4)
          property color c: Core.rgba(1, 0, 0, 1)
          property color h: Core.hsla(0.5, 1, 0.5, 1)
          property vector3d v: Core.vector3d(1, 2, 3)
      }
      """
    When the files are checked with statistics
    Then the check reports the lines:
      """
      all        6 of 6 tier 1 (100.0%)
      """

  Scenario: What Ljós.Core makes in tier 1 is what tier 2 makes, bare or under a name
    Given the tier 1 cross-check is on
    And the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      import Ljos.Core as Core
      Item {
          id: root
          objectName: "root"
          property real n: 3
          property point p: point(n, 4)
          property point q: Core.point(n, 4)
          property real pq: p.x + p.y + q.x + q.y
          property size s: size(5, n)
          property size t: Core.size(5, n)
          property real area: s.width * s.height + t.width * t.height
          property rect r: rect(1, 2, n, 4)
          property rect u: Core.rect(1, 2, n, 4)
          property real ends: r.x + r.width + u.x + u.width
          property color c: rgba(0.8, 0.4, 0.2, 1)
          property color d: Core.rgba(0.8, 0.4, 0.2, 1)
          property color h: Core.hsla(0, 1, 0.5, 1)
          property vector3d v: vector3d(1, 2, n)
          property vector3d w: Core.vector3d(1, 2, n)
          property real sum: v.x + v.y + v.z + w.x + w.y + w.z
      }
      """
    Then the property "pq" of "root" is 14
    And the property "area" of "root" is 30
    And the property "ends" of "root" is 8
    And the property "c" of "root" is "#cc6633"
    And the property "d" of "root" is "#cc6633"
    And the property "h" of "root" is "#ff0000"
    And the property "sum" of "root" is 12
    When the property "n" of "root" is set to 6
    Then the property "pq" of "root" is 20
    And the property "area" of "root" is 60
    And the property "ends" of "root" is 14
    And the property "sum" of "root" is 18
    And the log has no warning matching "tier 1 and tier 2 differ"

  Scenario: The check says a variable declared in a switch case runs dynamically
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          property int n: 0
          property string order: ""
          function pick() {
              switch (n) {
              case 1: { let t = "a"; order = t; break }
              case 2: let s = "b"; order = s
              }
          }
      }
      """
    When the files are checked with statistics
    Then the check reports the lines:
      """
      Main.qml:5:11: runs dynamically: statement: a variable declared in a switch case
      """

  Rule: An edited file runs dynamically

    Background:
      Given the files are compiled ahead of time
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int count: 0
          property real half: count / 2
          property string order: ""
          onCountChanged: order = order + "a" + count
        }
        """

    Scenario: A file edited while the application runs gives what its new text says
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int count: 0
          property real half: count / 4
          property string order: ""
          onCountChanged: order = order + "b" + count
        }
        """
      And a reload happens
      And the property "count" of "root" is set to 2
      Then the property "half" of "root" is 0.5
      And the property "order" of "root" is "b2"
      And the file "Scenario.qml" ran no compiled code

    Scenario: A compiled handler replaced while the application runs keeps the values and the order
      When the property "count" of "root" is set to 1
      Then the file "Scenario.qml" ran compiled code
      When the file "Scenario.qml" is changed to:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int count: 0
          property real half: count / 2
          property string order: ""
          onCountChanged: order = order + "b" + count
        }
        """
      And a reload happens
      And the property "count" of "root" is set to 2
      Then the property "order" of "root" is "a1b2"
      And the property "half" of "root" is 1
      And the file "Scenario.qml" ran no compiled code
