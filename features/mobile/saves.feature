# Sources:
#   docs/ARCHITECTURE.md (section 12.1: the device's side of a reload)
#   https://developer.android.com/tools/adb (`adb reverse`)
#   https://github.com/hal-c2/ljos-ui/issues/1245
#   https://github.com/hal-c2/ljos-ui/issues/2315
# A development build on a phone follows the developer's saves as
# `ljos android run --watch` sends them: the computer serves each save on a
# loopback port, `adb reverse` leads one the phone chose there, the
# application connects to it with the token it was started with, writes what
# comes where its user layer reads, and applies it with its state kept, as a
# reload on the desktop does (hot-reload/). The phone compiles: a
# development build links the compiler.
@ljos-only @android
Feature: A developer's saves reach the application on the phone
  While a development build runs on a phone, each file the developer saves
  on the computer is applied to it, keeping what the running application
  holds.

  Background:
    Given the file "Badge.qml":
      """qml
      import QtQuick
      Rectangle { objectName: "badge"; width: 20; height: 20; color: "red" }
      """
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"; visible: true
        property int taps: 0
        Column {
          Text { objectName: "label"; text: "before" }
          Badge {}
        }
      }
      """

  Scenario: A save is applied with the application's state kept
    When the property "taps" of "w" is set to 3
    And the file "Scenario.qml" is changed to:
      """qml
      import QtQuick
      Window {
        objectName: "w"; visible: true
        property int taps: 0
        Column {
          Text { objectName: "label"; text: "after" }
          Badge {}
        }
      }
      """
    And a reload happens
    Then the property "text" of "label" is "after"
    And the property "taps" of "w" is 3

  Scenario: A save of another file of the application is applied
    When the file "Badge.qml" is changed to:
      """qml
      import QtQuick
      Rectangle { objectName: "badge"; width: 30; height: 20; color: "blue" }
      """
    And a reload happens
    Then the property "width" of "badge" is 30

  # The process before had connected for the saves too, and what it leaves
  # at the computer's port is not the running application's.
  Scenario: A save reaches the application started anew
    When the developer connects to the inspector of the application started anew
    And the file "Badge.qml" is changed to:
      """qml
      import QtQuick
      Rectangle { objectName: "badge"; width: 40; height: 20; color: "green" }
      """
    And a reload happens
    Then the property "width" of "badge" is 40
