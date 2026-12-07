# Sources:
#   docs/ARCHITECTURE.md sections 19.4 and 19.7 (the inspector, what it masks)
#   docs/script-cost.md (a worker's script time in the recording)
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#echoMode-prop
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: A worker's name is told without a secret
  The inspector names a worker after its owner: in the script recording
  `app_frames` keeps, in the worker and thread rows of `app_processes` and
  in the name of the worker's inbox among the mailboxes. An owner's name
  may be bound to what a field that hides its text holds, so each answer
  is masked as a log is: what the field holds is told as `<redacted>`, in
  the structured answer and the text alike, even when the agent has not
  looked at the scene before. A worker's script is named in a line by the
  last part of its path, which is cut from the path once the path is
  masked, so a secret that spans a `/` leaves nothing of itself behind.

  Rule: A worker named after a password

    Background:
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

    Scenario: A worker named after a password is listed with the password masked
      When the agent calls the tool "app_frames" with:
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

    Scenario: The processes name a worker named after a password with the password masked
      When the agent calls the tool "app_processes" with:
        """json
        {}
        """
      Then the answer does not contain "hunter2"
      And the answer's text contains "w <redacted>"
      And the answer's text contains "mailbox WorkerScript \"w <redacted>\" (rest.js)"

    Scenario: A worker's inbox named after a password is masked when only the mailboxes are asked for
      When the agent calls the tool "app_processes" with:
        """json
        {"kind": "mailbox"}
        """
      Then the answer does not contain "hunter2"
      And the answer's text contains "mailbox WorkerScript \"w <redacted>\" (rest.js)"
      When the agent calls the tool "app_processes" with:
        """json
        {"kind": "mailbox", "mailbox": "WorkerScript \"w <redacted>\" (rest.js)"}
        """
      Then the answer's "/mailboxes" has 1 entries
      And the answer does not contain "hunter2"

  Rule: A worker whose script's path is a password

    Background:
      Given the file "private/secret.js":
        """js
        WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(message) }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 300; height: 200
          TextInput {
            id: pw; objectName: "pw"; width: 120; height: 20
            echoMode: TextInput.Password; text: "private/secret.js"
          }
          property var worker: WorkerScript {
            objectName: "keeper"
            source: pw.text
          }
          function send() { worker.sendMessage(1) }
        }
        """
      And the inspector is connected
      When 300 milliseconds pass

    Scenario: The processes name the worker's script with no part of the password
      When the agent calls the tool "app_processes" with:
        """json
        {}
        """
      Then the answer does not contain "secret.js"
      And the answer's text matches "^worker .*keeper.*, <redacted> on "
      And the answer's text contains "mailbox WorkerScript \"keeper\" (<redacted>)"

    Scenario: The script recording names the worker's script with no part of the password
      When the agent calls the tool "app_frames" with:
        """json
        {"script": true, "record": true}
        """
      And the method "send" of "root" is called
      And the agent calls the tool "app_frames" until the answer's "/workers/0/script_runs" is 1 within 3000 milliseconds, with:
        """json
        {"script": true}
        """
      Then the answer does not contain "secret.js"
      And the answer's text matches "^worker .*keeper.* [(]<redacted>[)]: "
