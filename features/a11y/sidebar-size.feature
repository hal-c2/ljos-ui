# Sources:
#   https://developer.apple.com/design/human-interface-guidelines/sidebars
#   https://developer.apple.com/documentation/appkit/nstableview/rowsizestyle
#   https://developer.apple.com/documentation/foundation/nsuserdefaults
#   docs/ARCHITECTURE.md (section 14, SystemPrefs)
# Qt has no such setting: sidebarRowHeight is ours, and the oracle cannot
# change what its platform prefers, so these scenarios run on Ljós only.

@ljos-only @a11y
Feature: A sidebar follows the size the user picked for its icons
  macOS lets the user pick how large a sidebar's icons are: small, medium
  or large, under Appearance settings. Apple asks a sidebar to follow it.
  An application reads the height of a sidebar row that size gives from
  Qt.styleHints.sidebarRowHeight, 24, 28 or 32 pixels, and its bindings
  follow when the user picks another.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Column {
        objectName: "root"
        property int row: Qt.styleHints.sidebarRowHeight
        Rectangle { objectName: "item"; width: 120; height: Qt.styleHints.sidebarRowHeight }
      }
      """

  Scenario: A system that says nothing has medium sidebar icons
    Then the property "row" of "root" is 28

  Scenario Outline: A row is as tall as the size the user picked
    When the system setting "sidebar icon size" changes to <size>
    Then the property "row" of "root" is <height>
    And the property "height" of "item" is <height>

    Examples:
      | size   | height |
      | small  | 24     |
      | medium | 28     |
      | large  | 32     |

  Scenario: A row follows the user back
    Given the system setting "sidebar icon size" is large
    When the system setting "sidebar icon size" changes to small
    Then the property "row" of "root" is 24
