# Sources:
#   docs/ARCHITECTURE.md (section 19.5, `ljos observe`)
# The observer is a Ljós tool: Qt has nothing to compare it with.

@ljos-only @desktop
Feature: The observer's memory page draws each part to scale
  The memory page lists the parts of what an application holds, one row
  a part: its name, its bytes and a bar. The bars share one scale, that
  of the largest part, so that a part that holds more has the longer bar
  and the rows can be compared at a glance.

  # It draws no image, so its images hold nothing, while the largest of
  # the other parts is drawn at the full scale, whichever it is. A row's
  # bar is the only part of it whose width changes with what it holds.
  Scenario: A part that holds more has the longer bar
    Given the QML:
      """qml
      import QtQuick
      Item {
        width: 200; height: 100
        Rectangle { width: 50; height: 50; color: "teal" }
      }
      """
    When the application is observed
    And the observer's "role=tab[name=\"Memory\"]" is clicked
    Then the observer's "role=row[name~=\"^(objects|script heap|reactive graph|text caches|scenes|renderers), \"]" is wider than its "role=row[name~=\"^images, \"]"
