# Sources:
#   docs/ARCHITECTURE.md sections 19.4, 19.5 and 19.7
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#echoMode-prop
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: The processes are told without what a hidden field holds
  `app_processes` names each row by the object it is for: its type and
  its objectName or id. An application may bind an objectName to what a
  field hides, so every row, whatever its kind, and every line of the
  text are masked as a line the application logged is: with every secret
  the inspector has seen a field hold.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Item {
        width: 200; height: 200
        TextInput {
          id: pin; objectName: "pin"; text: "s3cret-pin"
          width: 120; height: 20; echoMode: TextInput.Password
        }
        Timer { objectName: pin.text; interval: 250; repeat: true; running: true }
        Rectangle {
          y: 40; width: 10; height: 10
          NumberAnimation on x {
            objectName: pin.text; from: 0; to: 100; duration: 1000; loops: Animation.Infinite
          }
        }
        ErrorBoundary {
          objectName: pin.text
          catchExceptions: true
          Item {
            objectName: "content"; property int n: 0
            onNChanged: { throw new Error("no luck") }
          }
        }
      }
      """
    And the inspector is connected with the capabilities "inspect"

  Scenario: A Timer named after a hidden field is masked
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "timer"}
      """
    Then the answer does not contain "s3cret-pin"
    And the answer's "/processes/0/name" is "Timer \"<redacted>\""
    And the answer's text contains "Timer \"<redacted>\""

  Scenario: An animation named after a hidden field is masked
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "animation"}
      """
    Then the answer does not contain "s3cret-pin"
    And the answer's "/processes/0/name" is "NumberAnimation \"<redacted>\""
    And the answer's text contains "NumberAnimation \"<redacted>\""

  Scenario: What will wake the UI thread is masked
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "waker"}
      """
    Then the answer does not contain "s3cret-pin"
    And the answer's "/processes/0/name" is "Timer \"<redacted>\""
    And the answer's text contains "Timer \"<redacted>\""

  Scenario: A boundary named after a hidden field is masked in the supervision tree
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "supervisor"}
      """
    Then the answer does not contain "s3cret-pin"
    And the answer's "/processes/2/name" is "ErrorBoundary \"<redacted>\""
    And the answer's text contains "ErrorBoundary \"<redacted>\""

  Scenario: A row's locator is masked with its name
    When the agent calls the tool "app_processes" with:
      """json
      {"kind": "timer"}
      """
    Then the answer's "/processes/0/locator" is "#<redacted>"

  Scenario: Every kind at once is masked too
    When the agent calls the tool "app_processes"
    Then the answer does not contain "s3cret-pin"

  Scenario: The boundary that took a fault is masked in the fault's row
    When the property "n" of "content" is set to 1
    And the agent calls the tool "app_processes" with:
      """json
      {"kind": "fault"}
      """
    Then the answer does not contain "s3cret-pin"
    And the answer's "/faults" has 1 entries
    And the answer's "/faults/0/taken_by" is "ErrorBoundary \"<redacted>\""
    And the answer's text contains "taken by ErrorBoundary \"<redacted>\""
