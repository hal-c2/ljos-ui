# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html
#   docs/ARCHITECTURE.md principle 7 (bounded messages: a full mailbox refuses)
#   docs/ARCHITECTURE.md §3.2 (threads)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
#
# What qml6 6.11.2 showed (bin/qml, QT_QPA_PLATFORM=offscreen):
# - 1000 messages sent before the worker was ready were all answered, in order:
#   Qt's queue to a worker has no bound, so a worker that falls behind grows
#   the application without end.
# - An object or an array that holds itself (`o.self = o`) crashed qml6 in
#   `sendMessage` (core dumped).

@backlog
Feature: A worker's inbox holds 256 messages and refuses the rest
  `sendMessage` never makes the UI wait. A worker's inbox holds 256 messages
  it has not yet handled; a message sent to a full inbox is refused: it is
  dropped, counted, and the first refusal while the inbox stays full logs a
  warning naming the worker's file. A value that cannot be copied is refused
  the same way, with a warning that says why, and the application goes on.

  Background:
    Given the file "slow.js":
      """js
      WorkerScript.onMessage = function (message) {
          if (message === "wait") {
              // Says it holds before it holds, so the burst lands while it does.
              WorkerScript.sendMessage("holding")
              const end = Date.now() + 1000; while (Date.now() < end) { }
          }
          WorkerScript.sendMessage(message)
      }
      """

  # In Qt the queue grows without bound; a bounded inbox refuses instead.
  @qt-diverges
  Scenario: Messages past a full inbox are refused, once logged, and the rest answered
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int answered: 0
          property var worker: WorkerScript {
              id: script
              source: "slow.js"
              onMessage: (answer) => {
                  if (answer === "holding") root.burst(300)
                  else root.answered += 1
              }
          }
          function hold() { script.sendMessage("wait") }
          function burst(n) { for (let i = 0; i < n; i++) script.sendMessage(i) }
      }
      """
    When 300 milliseconds pass
    And the method "hold" of "root" is called
    And 1500 milliseconds pass
    Then the property "answered" of "root" is 257
    And the log has 1 warning matching "slow\.js.*full"
    And the application has no fault

  # Once the worker has caught up, a small burst is taken whole: no message refused, no second warning.
  @qt-diverges
  Scenario: A worker that has caught up takes messages again
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int answered: 0
          property var worker: WorkerScript {
              id: script
              source: "slow.js"
              onMessage: (answer) => {
                  if (answer === "holding") root.burst(300)
                  else root.answered += 1
              }
          }
          function hold() { script.sendMessage("wait") }
          function burst(n) { for (let i = 0; i < n; i++) script.sendMessage(i) }
      }
      """
    When 300 milliseconds pass
    And the method "hold" of "root" is called
    And 1500 milliseconds pass
    And the method "burst" of "root" is called with 10
    And 300 milliseconds pass
    Then the property "answered" of "root" is 267
    And the log has 1 warning matching "slow\.js.*full"

  # Qt crashes copying a value that holds itself.
  @qt-diverges
  Scenario Outline: A value that cannot be copied is refused with a warning (<case>)
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property var worker: WorkerScript {
              id: script
              source: "slow.js"
              onMessage: (answer) => root.reply = answer
          }
          function sendBad() { <make>; script.sendMessage({ value: bad }) }
          function send(text) { script.sendMessage(text) }
      }
      """
    When 300 milliseconds pass
    And the method "sendBad" of "root" is called
    And the method "send" of "root" is called with "after"
    And 300 milliseconds pass
    Then the log has a warning matching "slow\.js.*<warning>"
    And the property "reply" of "root" is "after"
    And the application has no fault

    Examples:
      | case                  | make                                                                  | warning   |
      | holds itself          | const bad = {}; bad.self = bad                                        | itself    |
      | array holds itself    | const bad = []; bad.push(bad)                                         | itself    |
      | nested past 512 deep  | let bad = 0; for (let i = 0; i < 600; i++) bad = [bad]                | deep      |
      | a getter throws       | const bad = { get g() { throw new Error("no g") } }                   | no g      |
