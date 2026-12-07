# Sources:
#   docs/ARCHITECTURE.md §6.1 (a hard limit on one run of JavaScript)
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted)
#   https://github.com/hal-c2/ljos-ui/issues/1072

# Qt has no time limit on JavaScript, so nothing is interrupted there.
@ljos-only
Feature: The interrupt for a handler that ran too long stops that handler
  A handler that sets off many change handlers, or makes many objects, can run past the time one
  dispatch of JavaScript may take with what it sets off. Each of those runs is short and within
  its own limit, so the interrupt waits for the handler: the run it is in at that moment finishes,
  and the handler is stopped when it goes on. The fault names the handler, not a run it set off.
  The handler's limit is held for one more slice at most: work it sets off that does not give
  control back to the handler is stopped in that work.

  Background:
    Given JavaScript is timed by a clock on which native work a script asks for takes 0 seconds
    And one run of JavaScript may take 0.2 seconds
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int a: 0
        property int seen: 0
        property bool caughtUp: seen === a
        function work() { var n = 0; for (var i = 0; i < 30000; i++) n += i; return a }
        onAChanged: { work(); seen = a }
        function bump() { for (var k = 1; k <= 400; k++) a = k }
        Component {
          id: kid
          Item { property int v: root.work() }
        }
        function make() { for (var k = 0; k < 400; k++) kid.createObject(root).v }
        property int behind: {
          var n = 0; for (var i = 0; i < children.length; i++) if (children[i].v !== a) n++; return n
        }
        Component {
          id: many
          Item { Repeater { model: 2000; delegate: Item { property int v: root.work() } } }
        }
        function makeMany() { many.createObject(root) }
      }
      """

  Scenario: The change handler running when the handler ran too long finishes
    When the method "bump" of "root" is called
    Then the application fault is a "JsInterrupted" matching "interrupted"
    And the log has no warning matching "interrupted after .*, in `"
    And the property "caughtUp" of "root" is true

  Scenario: The binding of an object made when the handler ran too long finishes
    When the method "make" of "root" is called
    Then the application fault is a "JsInterrupted" matching "interrupted"
    And the log has no warning matching "interrupted after .*, in `"
    And the property "behind" of "root" is 0

  Scenario: Making that does not give control back to the handler is still stopped
    When the method "makeMany" of "root" is called
    Then the application fault is a "JsInterrupted" matching "interrupted"
    And the log has a warning matching "interrupted after .*, in `binding`"
