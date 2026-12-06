# Sources:
#   docs/ARCHITECTURE.md sections 19.4 and 19.7 (the inspector, what it masks)
#   docs/script-cost.md (a worker's script time in the recording)
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#echoMode-prop
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: A worker's name in the script recording is told without a secret
  `app_frames` with `script` names each worker that ran script in the
  recording after its owner. An owner's name may be bound to what a field
  that hides its text holds, so the answer is masked as a log is: what the
  field holds is told as `<redacted>`, in the structured answer and the
  text alike, even when the agent has not looked at the scene before.

  Scenario: A worker named after a password is listed with the password masked
    Given the file "rest.js":
      """js
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(message) }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property int answered: 0
        TextInput {
          id: pw; objectName: "pw"; width: 120; height: 20
          echoMode: TextInput.Password; text: "hunter2"
        }
        property var worker: WorkerScript {
          objectName: "w " + pw.text
          source: "rest.js"
          onMessage: root.answered += 1
        }
        function send() { worker.sendMessage(1) }
      }
      """
    And the inspector is connected
    When 300 milliseconds pass
    And the agent calls the tool "app_frames" with:
      """json
      {"script": true, "record": true}
      """
    And the method "send" of "root" is called
    And the agent calls the tool "app_frames" until the answer's "/workers/0/script_runs" is 1 within 3000 milliseconds, with:
      """json
      {"script": true}
      """
    Then the answer's "/workers" has 1 entries
    And the answer does not contain "hunter2"
    And the answer's text contains "w <redacted>"
