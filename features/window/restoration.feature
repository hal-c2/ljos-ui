# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1289
#   https://developer.apple.com/documentation/appkit/nswindowrestoration
#
# @ljos-only: Qt's Window has no restorationId.

@ljos-only
Feature: A window comes back as it was
  A window with a restorationId is kept under that name: where it was,
  how large, and whether it was maximized or full screen. A window of the
  same name made later, in this run or the next, comes back so. What the
  application declares a saveState() function to say is kept when the
  window closes, or when the application ends with it open, and given to
  restoreState(state) on the window made later.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "first"
        restorationId: "editor"
        width: 300; height: 200; visible: true
        property string draft: ""
        function saveState() { return { draft: draft } }
      }
      """
    And the file "Later.qml":
      """qml
      import QtQuick
      Window {
        objectName: "later"
        restorationId: "editor"
        width: 300; height: 200; visible: true
        property string draft: "nothing"
        function restoreState(state) { draft = state.draft }
      }
      """

  Scenario: The window comes back where it was, as large as it was
    When the property "x" of "first" is set to 40
    And the property "y" of "first" is set to 30
    And the property "width" of "first" is set to 320
    And the method "close" of "first" is called
    And "Later.qml" is loaded
    Then the property "x" of "later" is 40
    And the property "y" of "later" is 30
    And the property "width" of "later" is 320
    And the property "height" of "later" is 200

  Scenario: A window that was maximized comes back maximized
    When the method "showMaximized" of "first" is called
    And the method "close" of "first" is called
    And "Later.qml" is loaded
    Then the property "visibility" of "later" is 4

  Scenario: A window that was full screen comes back full screen
    When the method "showFullScreen" of "first" is called
    And the method "close" of "first" is called
    And "Later.qml" is loaded
    Then the property "visibility" of "later" is 5

  Scenario: What the application said of a window still open when it ended is given back
    When the property "draft" of "first" is set to "half a letter"
    And the application ends
    And "Later.qml" is loaded
    Then the property "draft" of "later" is "half a letter"

  Scenario: What the application said of the window is given back
    When the property "draft" of "first" is set to "half a letter"
    And the method "close" of "first" is called
    And "Later.qml" is loaded
    Then the property "draft" of "later" is "half a letter"

  Scenario: A window of another name starts as it is declared
    Given the file "Other.qml":
      """qml
      import QtQuick
      Window {
        objectName: "other"
        restorationId: "viewer"
        x: 5; width: 300; height: 200; visible: true
        property string draft: "nothing"
        function restoreState(state) { draft = state.draft }
      }
      """
    When the property "x" of "first" is set to 40
    And the method "close" of "first" is called
    And "Other.qml" is loaded
    Then the property "x" of "other" is 5
    And the property "draft" of "other" is "nothing"
