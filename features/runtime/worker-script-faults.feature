# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html
#   docs/ARCHITECTURE.md §9.3 (faults: JsInterrupted, JsOutOfMemory, Panic)
#   docs/ARCHITECTURE.md §9.4 (Supervisor: UI boundaries, ErrorBoundary)
#   docs/ARCHITECTURE.md §6.1 (the script heap and its limit)
#   https://github.com/hal-c2/ljos-ui/issues/990 (WorkerScript: isolated script runtimes)
#
# What qml6 6.11.2 showed (bin/qml, QT_QPA_PLATFORM=offscreen):
# - A WorkerScript destroyed while its script ran `for (;;) {}`: the UI went on,
#   and the application could not quit; it was killed by `timeout` after 8 s.
# - A new `source` while the old script ran `for (;;) {}`: `ready` stayed
#   false, the new script never answered, and quitting hung the same way.
# - `Qt.quit()` while a worker's script ran `for (;;) {}` hung until killed.
# - Qt has no limit on a worker's heap and no fault for a worker: an exception
#   is a warning and nothing else (language/worker-script.feature).

Feature: A worker's faults stay in its worker
  Each WorkerScript runs its script in a runtime of its own, on a thread of
  its own, with a heap of its own held to the application's script heap
  limit. What goes wrong there is that worker's fault: the UI and every other
  worker go on. Stopping a worker stops its script, even one that never
  returns, so a worker never keeps the application from quitting.
  A worker answers when its thread gets to it, which on a loaded machine is
  later than any short pause, so each scenario waits for what it is about,
  not for a time.

  Background:
    Given the file "echo.js":
      """js
      var count = 0
      WorkerScript.onMessage = function (message) {
          // Says it spins before it spins, so the UI acts on a script that runs.
          if (message === "spin") { WorkerScript.sendMessage("spinning"); for (;;) { } }
          count += 1
          WorkerScript.sendMessage(message + count)
      }
      """

  # In Qt the script spins on and the application can no longer quit.
  @qt-diverges
  Scenario: Destroying a worker stops a script that never returns
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property var made: null
          property bool dropped: false
          property Component maker: Component {
              WorkerScript {
                  source: "echo.js"
                  onMessage: (answer) => { if (answer === "spinning") root.drop() }
              }
          }
          function start() { made = maker.createObject(root); made.sendMessage("spin") }
          function drop() { dropped = true; made.destroy() }
      }
      """
    When the method "start" of "root" is called
    Then the property "dropped" of "root" becomes true within 10000 milliseconds
    And the application runs no worker
    And the application has no fault
    And the log has no warnings

  # In Qt the old script spins on, `ready` stays false and the new script never answers.
  # Ljós's old script answers what it was sent for 250 ms, then what still runs is cut off.
  @qt-diverges
  Scenario: A new source stops a script that never returns and runs the new one
    Given the file "again.js":
      """js
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage("again " + message) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property bool ready: script.ready
          property bool switched: false
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: (answer) => {
                  if (answer === "spinning") root.switchTo("again.js")
                  else root.reply = answer
              }
          }
          function send(text) { script.sendMessage(text) }
          function switchTo(file) { script.source = file; switched = true }
      }
      """
    When the method "send" of "root" is called with "spin"
    Then the property "switched" of "root" becomes true within 10000 milliseconds
    When the method "send" of "root" is called with "c"
    Then the property "reply" of "root" becomes "again c" within 10000 milliseconds
    And the property "ready" of "root" is true
    And the application runs 1 worker
    And the application has no fault

  @ljos-only
  Scenario: A script that never returns holds up neither the UI nor another worker
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property int clicks: 0
          property var stuck: WorkerScript {
              id: stuck
              source: "echo.js"
              onMessage: (answer) => { if (answer === "spinning") other.sendMessage("b") }
          }
          property var other: WorkerScript {
              id: other
              source: "echo.js"
              onMessage: (answer) => root.reply = answer
          }
          function send() { stuck.sendMessage("spin") }
          function click() { clicks += 1 }
      }
      """
    When the method "send" of "root" is called
    Then the property "reply" of "root" becomes "b1" within 10000 milliseconds
    When the method "click" of "root" is called
    Then the property "clicks" of "root" is 1
    And the application has no fault

  # Qt has no heap limit for a worker: its script takes what the process has.
  @qt-diverges
  Scenario: A worker that runs out of heap is a fault, and the worker answers the next message
    Given the script heap is limited to 32 MiB
    And the file "hog.js":
      """js
      WorkerScript.onMessage = function (message) {
          if (message === "hog") { const kept = []; for (;;) kept.push(new ArrayBuffer(1048576)) }
          WorkerScript.sendMessage("ok " + message)
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property var worker: WorkerScript {
              id: script
              source: "hog.js"
              onMessage: (answer) => root.reply = answer
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When the method "send" of "root" is called with "hog"
    And the method "send" of "root" is called with "after"
    Then the property "reply" of "root" becomes "ok after" within 10000 milliseconds
    And the application fault is a "JsOutOfMemory" matching "hog\.js"

  # Each worker has the whole limit to itself: one that fills its heap leaves the others theirs.
  @qt-diverges
  Scenario: A worker's heap is its own
    Given the script heap is limited to 32 MiB
    And the file "keep.js":
      """js
      const kept = []
      WorkerScript.onMessage = function (megabytes) {
          for (let i = 0; i < megabytes; i++) kept.push(new ArrayBuffer(1048576))
          WorkerScript.sendMessage(kept.length)
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int first: 0
          property int second: 0
          property var a: WorkerScript { id: a; source: "keep.js"; onMessage: (n) => root.first = n }
          property var b: WorkerScript { id: b; source: "keep.js"; onMessage: (n) => root.second = n }
          function fill() { a.sendMessage(20); b.sendMessage(20) }
      }
      """
    When the method "fill" of "root" is called
    Then the property "first" of "root" becomes 20 within 10000 milliseconds
    And the property "second" of "root" becomes 20 within 10000 milliseconds
    And the application has no fault

  # A first fault of the heap is tried again at once, which clears `fault`:
  # what the boundary took is read when it fails.
  @ljos-only
  Scenario: An ErrorBoundary around a worker takes its fault
    Given the file "hog.js":
      """js
      WorkerScript.onMessage = function () { const kept = []; for (;;) kept.push(new ArrayBuffer(1048576)) }
      """
    And the script heap is limited to 32 MiB
    And the QML:
      """qml
      import QtQml
      import Ljos
      ErrorBoundary {
          id: boundary
          objectName: "boundary"
          property string kind: ""
          property bool named: false
          onFailedChanged: if (failed) {
              kind = fault.kind
              named = fault.message.endsWith("hog.js: JS out of memory")
          }
          property var worker: WorkerScript { id: script; source: "hog.js" }
          function send() { script.sendMessage(0) }
      }
      """
    When the method "send" of "boundary" is called
    Then the property "kind" of "boundary" becomes "JsOutOfMemory" within 10000 milliseconds
    And the property "named" of "boundary" is true
    And the log has a warning matching "ErrorBoundary: JS out of memory, making the content again"
    And the application has no fault

  @ljos-only
  Scenario: A worker that panics ends, says so, and refuses what is sent after
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property bool ready: script.ready
          property var worker: WorkerScript { id: script; objectName: "script"; source: "echo.js" }
          function send(text) { script.sendMessage(text) }
      }
      """
    Then the property "ready" of "root" becomes true within 10000 milliseconds
    When the worker of "script" panics with "boom"
    Then the property "ready" of "root" becomes false within 10000 milliseconds
    And the application fault is a "Panic" matching "boom"
    When the method "send" of "root" is called with "after"
    Then the property "ready" of "root" is false
    And the log has a warning matching "echo\.js.*stopped"
    And the application runs no worker

  # Qt shows these as warnings and has no faults to read
  # (language/worker-script.feature has the warnings). A script that never
  # answers has nothing to wait for, so time passes: as much as its thread
  # needs to come to rest, up to what is said.
  @ljos-only
  Scenario Outline: An exception in a worker's script is a warning, not a fault (<case>)
    Given the file "broken.js":
      """js
      <script>
      WorkerScript.onMessage = function (message) {
          if (message === "boom") throw new Error("boom")
          WorkerScript.sendMessage("ok " + message)
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: "none"
          property var worker: WorkerScript {
              id: script
              source: "<source>"
              onMessage: (answer) => root.reply = answer
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When the method "send" of "root" is called with "boom"
    And the method "send" of "root" is called with "after"
    And 10000 milliseconds pass
    Then the property "reply" of "root" is "<reply>"
    And the application has no fault

    Examples:
      | case                | source     | script                       | reply    |
      | throw in a handler  | broken.js  | var fine = 1                 | ok after |
      | syntax error        | broken.js  | var x = (1                   | none     |
      | throw at the top    | broken.js  | throw new Error("top level") | none     |
      | missing file        | missing.js | var fine = 1                 | none     |

  @ljos-only
  Scenario: A worker given a time limit is interrupted, and answers the next message
    Given the worker time limit is 200 milliseconds
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: (answer) => root.reply = answer
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When the method "send" of "root" is called with "spin"
    And the method "send" of "root" is called with "after"
    Then the property "reply" of "root" becomes "after1" within 10000 milliseconds
    And the application fault is a "JsInterrupted" matching "echo\.js"
