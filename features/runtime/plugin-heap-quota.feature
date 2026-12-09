# Sources:
#   docs/ARCHITECTURE.md section 16 (plugins), section 9.4 (UI boundaries restart from their component)
#   https://github.com/hal-c2/ljos-ui/issues/671 (a quota of the script heap for each plugin)
# Qt has no such quota: every component of an engine shares one heap, to its end.

@ljos-only
Feature: A plugin is held to its part of the script heap
  The application may say the files under a directory are one plugin.
  What the script of those files makes is charged to the plugin until it
  is freed, whoever frees it, and the plugin may hold a quarter of the
  script heap's limit, or a quota the application gives it. A run of the
  plugin's script that would take it past that is refused room, as at the
  limit, and fails as running out of script memory, naming the plugin: a
  resource fault, which the plugin's error boundary meets and retries. The
  rest of the application keeps the room past the quota, so one plugin
  that keeps all it makes stops there and not at the heap's limit.

  The cost is a byte of each allocation's header and a compare when one
  is made: nothing runs on a timer.

  Background:
    Given the script heap is limited to 32 MiB
    And the files under "plugins" are a plugin
    # The store outlives the component that fills it, as a cache would.
    And the file "plugins/store.js":
      """js
      .pragma library
      const kept = []
      function keep(bytes) { kept.push(new ArrayBuffer(bytes)); return kept.length }
      """
    And the file "plugins/Grower.qml":
      """qml
      import QtQuick
      import "store.js" as Store
      Item {
        objectName: "grower"
        property int kept: 0
        Timer {
          interval: 100; repeat: true; running: true
          onTriggered: parent.kept = Store.keep(2097152)
        }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property int made: 0
        function make() { const b = new ArrayBuffer(12582912); made = b.byteLength }
        Loader { objectName: "loader"; source: "plugins/Grower.qml" }
      }
      """

  Scenario: A plugin that keeps all it makes leaves the rest of the application its room
    When 3 seconds pass
    And the method "make" of "root" is called
    Then the property "made" of "root" is 12582912

  Scenario: The plugin's part meets the resource fault and is loaded again
    When 3 seconds pass
    Then the log has a warning matching "file:///plugins/ is at its quota of 8.0 MiB"
    And the log has a warning matching "Loader: its item ran out of script memory"

  Scenario: An agent reads what each plugin holds of the script heap
    Given the inspector is connected with the capabilities "inspect"
    When 3 seconds pass
    And the agent calls the tool "app_metrics" with:
      """json
      {"memory": {}}
      """
    Then the answer's "/script/owners/0/name" is "file:///plugins/"
    And the answer's "/script/owners/0/quota" is 8388608
    And the answer's "/script/owners/0/bytes" is at least 1
    And the answer's "/script/owners/0/bytes" is at most 8388608
    And the answer's text contains "file:///plugins/ holds"
