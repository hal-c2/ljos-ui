# Sources:
#   docs/ARCHITECTURE.md §9.2 (nested runs: objects made because of what a script wrote)
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted)
#   https://doc.qt.io/qt-6/qml-qtquick-repeater.html

# Qt has no time limit on JavaScript to compare with.
@ljos-only
Feature: Objects a handler's write makes are not the handler's time
  A handler that writes a view's model, a Loader's `active` or an Instantiator's model has
  objects made because of it, and their bindings are evaluated as they are made. That is the
  work of making what the handler asked for, as the making itself is: each binding is held to a
  limit of its own, and none of it counts against the handler's JavaScript. A handler cut short
  there would leave the view half-made. A binding that never returns is still stopped.

  Background:
    Given JavaScript is timed by a clock on which native work a script asks for takes 1 seconds
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int asked: 0
        property int count: 0
        property bool spin: false
        property bool go: false
        onGoChanged: count = asked
        Repeater {
          id: rows
          model: root.count
          Item {
            property bool done: {
              if (root.spin) for (;;) { }
              let s = 0; for (let i = 0; i < 1500000; i++) s += i; return s > 0
            }
          }
        }
        property int made: rows.count
      }
      """

  # Each delegate's binding takes about half the limit: ten of them are more
  # than a dispatch's JavaScript may take with its nested runs.
  Scenario: The bindings of the delegates a handler's write makes all run
    When the property "asked" of "root" is set to 10
    And the property "go" of "root" is set to true
    Then the property "made" of "root" is 10
    And the log has no warning matching "interrupted"

  Scenario: A delegate's binding that never returns is still stopped
    When the property "spin" of "root" is set to true
    And the property "asked" of "root" is set to 1
    And the property "go" of "root" is set to true
    Then the log has a warning matching "interrupted after .* \(onGoChanged\), in .binding."
