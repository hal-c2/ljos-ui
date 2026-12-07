# Sources:
#   docs/ARCHITECTURE.md §6.1 (a hard limit on one run of JavaScript)
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted)
#   https://github.com/hal-c2/ljos-ui/issues/1064

# Qt has no time limit on JavaScript, so nothing cuts a binding off there.
@ljos-only
Feature: A binding a script's interrupt cut off runs again
  A handler that makes many objects, or reads many bindings for the first time, can run past
  the time one dispatch of JavaScript may take, its nested runs included. The interrupt then
  stops whichever binding is running, though that binding is cheap. It has no value yet and has read nothing, so it
  holds its type's default for now, and runs again by itself after a wait, as what else an
  interrupt stopped does. From then on it follows what it reads.

  Background:
    Given JavaScript is timed by a clock on which native work a script asks for takes 0 seconds
    And one run of JavaScript may take 0.2 seconds
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int a: 7
        Component {
          id: kid
          Item { property int v: root.work() }
        }
        function work() { var n = 0; for (var i = 0; i < 30000; i++) n += i; return a }
        function make() { for (var k = 0; k < 400; k++) kid.createObject(root).v }
        property int behind: {
          var n = 0
          for (var i = 0; i < children.length; i++) if (children[i].v !== a) n++
          return n
        }
      }
      """

  Scenario: The binding the interrupt stopped catches up
    When the method "make" of "root" is called
    Then the application fault is a "JsInterrupted" matching "interrupted"
    When 1 second passes
    And the property "a" of "root" is set to 8
    Then the property "behind" of "root" is 0
