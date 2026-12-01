# Sources:
#   docs/ARCHITECTURE.md §6.1 (a hard limit on one run of JavaScript)
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted)
#   docs/DIALECT.md (§4.4: TypeScript modules)
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html

# Qt has no time limit on JavaScript to compare with.
@ljos-only
Feature: A script a file imports is loaded with the time a load has
  A script imported by path (`import "world.ts" as World`) runs its top level once, the first
  time something reads it, and that is often a binding. Working out a table there is loading, as
  a file's own module is, so it has the time limit a load has rather than the binding's, and the
  binding that happened to read it first is not cut off for it. A script whose top level never
  returns is still stopped, and the warning says which script it was. Here a poll of the interrupt
  takes ten milliseconds, one run may take half a second and a load two.

  Background:
    Given JavaScript is timed by a clock on which native work a script asks for takes 0 seconds
    And one run of JavaScript may take 0.5 seconds
    And the file "table.ts":
      """ts
      function count(n: number): number {
        let s: number = 0
        for (let i = 0; i < n; i++) { s = s + 1 }
        return s
      }
      // Longer than a binding may run, shorter than a load may.
      export const total: number = count(400000)
      """
    And the file "spin.ts":
      """ts
      function forever(): number {
        let s: number = 0
        for (;;) { s = s + 1 }
      }
      export const total: number = forever()
      """

  Scenario: A binding that reads a script first gets what its top level worked out
    Given the QML:
      """qml
      import QtQuick
      import "table.ts" as Table
      Item {
        objectName: "root"
        property real total: Table.total
      }
      """
    Then the property "total" of "root" is 400000
    And the log has no warning matching "interrupted"

  Scenario: Every binding that reads the script reads the one it made
    Given the QML:
      """qml
      import QtQuick
      import "table.ts" as Table
      Item {
        objectName: "root"
        property real first: Table.total
        property real second: Table.total * 2
      }
      """
    Then the property "first" of "root" is 400000
    And the property "second" of "root" is 800000
    And the log has no warning matching "interrupted"

  Scenario: A script whose top level never returns is stopped and named
    Given the QML:
      """qml
      import QtQuick
      import "spin.ts" as Spin
      Item {
        objectName: "root"
        property real total: Spin.total ?? -1
      }
      """
    Then the log has a warning matching "spin\.ts: .*interrupted"
