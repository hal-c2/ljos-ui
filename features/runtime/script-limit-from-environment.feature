# Sources:
#   docs/ARCHITECTURE.md §6.1 (a hard limit on one run of JavaScript)
#   docs/design/health.md (LJOS_TURN_BUDGET_MS, the turn budget's variable)

@ljos-only @headless
Feature: The time one run of script may take, set for a slow machine
  A run of JavaScript that goes past its hard limit is stopped (100 ms in
  an optimised build). On a machine far slower than the ones that limit is
  meant for, an emulated one say, a script that finishes in time
  elsewhere is stopped half way. `LJOS_JS_SLICE_MS` sets the limit for one
  run of a program, as `LJOS_TURN_BUDGET_MS` sets its turn budget; 0
  leaves the default.

  Background:
    Given the file "Main.qml":
      """qml
      import QtQuick
      Item {
          Timer { interval: 10; running: true; onTriggered: Qt.quit() }
          Component.onCompleted: {
              const end = Date.now() + 1500
              while (Date.now() < end) { }
              console.log("finished")
          }
      }
      """

  Scenario: A script past the default limit is stopped
    When the packed application runs
    Then the packed application's errors mention "interrupted"
    And the packed application's errors do not mention "finished"

  Scenario: A longer limit lets it finish
    When the packed application runs with "LJOS_JS_SLICE_MS" set to "10000"
    Then the packed application's errors mention "debug: finished"
    And the packed application's errors do not mention "interrupted"

  Scenario: Zero leaves the default
    When the packed application runs with "LJOS_JS_SLICE_MS" set to "0"
    Then the packed application's errors mention "interrupted"
