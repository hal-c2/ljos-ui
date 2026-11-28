# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   https://lucide.dev/icons/
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with, so
# every scenario is `@ljos-only`.

@ljos-only
Feature: Ljós's own style: the marks an Icon knows
  An Icon of Ljos.Controls draws the Lucide mark it is named, for the marks
  a toolbar most often shows.

  Scenario Outline: An icon named after a toolbar mark draws it
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls
      Item {
        width: 100; height: 100
        Icon { id: icon; objectName: "icon"; name: "<name>" }
        property bool drawn: (icon.paths[icon.name] ?? "").startsWith("M")
        objectName: "root"
      }
      """
    Then the property "drawn" of "root" is true

    Examples:
      | name   |
      | bold   |
      | camera |
      | italic |
      | mail   |
      | share  |

  Scenario: An icon whose name is no mark draws nothing
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls
      Item {
        objectName: "root"
        Icon { id: icon; name: "no-such-mark" }
        property bool drawn: icon.paths[icon.name] !== undefined
      }
      """
    Then the property "drawn" of "root" is false
