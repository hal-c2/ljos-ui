# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html
#   docs/ARCHITECTURE.md §3.2 (threads: a worker is a thread of its own)
#   docs/ARCHITECTURE.md principle 7 (threads talk to the Engine through messages)
# Verified on Qt 6.11.2 (qml6, offscreen).
#
# What qml6 6.11.2 showed (bin/qml with QT_QPA_PLATFORM=offscreen and a cache
# of its own; each rule below was set by one of these runs):
# - `import QtQml` alone, or `import QtQuick` alone, makes WorkerScript a type.
# - `ready` is false while the root is completed and turns true a moment later.
#   Messages sent before then are kept and answered in order (1000 of them came
#   back, in order); a flood of 5000 replies came back in order too.
# - Without a `source`, `ready` stays false and a message is dropped, with
#   nothing logged.
# - A new `source` turns `ready` false, then true, and runs a fresh script: its
#   variables start again. What was sent before the change, even in the same
#   turn, is answered by the old script; what is sent after it, by the new one
#   (five runs of five, a new file and one loaded before).
# - While the old script still works on what it was sent, the new one is not
#   ready: `ready` turns false at the change and true only after the old
#   script's answer has come (qml6 6.12.1, three runs).
# - An exception in the handler is a warning, `file:line: Name: message`, and
#   the next message is answered. A syntax error (`file:line:column:`), a
#   throw at the top of the script and a missing file are warnings too;
#   `ready` turns true all the same, and messages are dropped with nothing
#   more logged. A missing file reads `missing.js:1: SyntaxError: No such file
#   or directory`; the scenario holds only the name, so Ljós may word it better.
# - In the worker: `console`, `print`, `Qt`, `XMLHttpRequest` and `Promise`
#   (its jobs run), no `setTimeout`, no `globalThis`. `WorkerScript` has only
#   `sendMessage` and `onMessage`. The worker's `Qt.rect` gives the fields and
#   the edges `left`, `right`, `top`, `bottom`; `Qt.point`, `Qt.size` and
#   `Qt.rect` print as `QPointF(1, 2)`, `QSizeF(3, 4)`, `QRectF(1, 2, 3, 4)`;
#   `Qt.vector3d` prints `undefined`. Ljós's worker has the `Qt` that makes
#   values only, and no `XMLHttpRequest`.
# - An `.mjs` source is a module: it imports `./helper.mjs`. A `.js` source
#   cannot `.import` another script (`ReferenceError: H is not defined`).
# - A message is copied as the Examples below say. Besides them: -0 stays -0,
#   2^53 + 1 is the double 2^53, the same object reached twice is copied twice,
#   an Error is a plain object of `stack`, `fileName`, `lineNumber` and
#   `message`, then the properties it was given (`code`), and not an Error;
#   a `url` is `{}` (Ljós gives its text); `Qt.size` and `Qt.rect` are their
#   fields, a rect's edges with them. An object or array that holds itself
#   crashed qml6; Ljós refuses that send (runtime/worker-script-inbox.feature).
# - A `list<>` property, sent whole or inside a value, is not an array: it is
#   an object of its indices. A list of values (`list<int>`) has no `length`;
#   a list of objects has its objects `undefined` and a `length`. A `var`
#   holding an array stays an array (arrays-to-a-worker.feature).
# - A ListModel sent to the worker is the same model: what the worker appends
#   shows in the UI after the worker calls `sync()`, and not before.
# - Destroying a WorkerScript while its script works: no reply arrives and
#   nothing is logged. (A script that never returns kept Qt from quitting;
#   Ljós stops it, runtime/worker-script-faults.feature.)
# - In 2 runs of 20, on fresh files, whether the WorkerScript was in the root
#   file or in a component a driver made, qml6's worker never turned ready: no
#   reply and no warning after 900 ms (4 of 44 scenarios in one parity run,
#   different ones each run). A parity failure on Qt with `ready` false and no
#   reply at all is that, not a wrong rule. The same files run again: 0 of 20.
# - Every WorkerScript under a QtObject logs `qt.core.qobject.connect:
#   QObject::connect(QJSEngine, QtObject): invalid nullptr parameter` as it is
#   made, source or not. It says nothing about the worker, so Ljós does not
#   copy it, and "nothing logged" below is checked as nothing about the worker.
# - The syntax error `var x = (1` then a line `WorkerScript.onMessage = …`
#   reads `broken.js:2:7: SyntaxError: Expected token `,'`. The column is where
#   Qt's own parser gave up; the scenario holds the line, not the column.

@qt-parity
Feature: WorkerScript runs a script on a thread of its own
  A WorkerScript loads its `source` on a thread of its own. `sendMessage`
  copies a value to the script's `WorkerScript.onMessage`; the script's
  `WorkerScript.sendMessage` copies a value back to the `message` signal. The
  UI never waits for the script, and the script sees no QML object.

  Background:
    Given the file "echo.js":
      """js
      var count = 0
      WorkerScript.onMessage = function (message) {
          count += 1
          WorkerScript.sendMessage({ echo: message, count: count })
      }
      """
    And the file "again.js":
      """js
      var count = 0
      WorkerScript.onMessage = function (message) {
          count += 1
          WorkerScript.sendMessage({ echo: "again " + message, count: count })
      }
      """

  Scenario: The script's answer comes back as the message signal
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: ""
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: (answer) => root.reply = answer.echo + " " + answer.count
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with "hello"
    And 300 milliseconds pass
    Then the property "reply" of "root" is "hello 1"

  Scenario: The worker is ready only after the root is completed
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property bool readyAtStart: true
          property bool ready: script.ready
          property var worker: WorkerScript { id: script; source: "echo.js" }
          Component.onCompleted: readyAtStart = script.ready
      }
      """
    When 300 milliseconds pass
    Then the property "readyAtStart" of "root" is false
    And the property "ready" of "root" is true

  Scenario: What is sent before the worker is ready is answered in order
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string replies: ""
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: (answer) => root.replies += answer.echo + answer.count + " "
          }
          Component.onCompleted: { for (const m of ["a", "b", "c"]) script.sendMessage(m) }
      }
      """
    When 300 milliseconds pass
    Then the property "replies" of "root" is "a1 b2 c3 "

  Scenario: Without a source a message is dropped and nothing is logged
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: "none"
          property bool ready: script.ready
          property var worker: WorkerScript {
              id: script
              onMessage: (answer) => root.reply = answer.echo
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with "hello"
    And 300 milliseconds pass
    Then the property "reply" of "root" is "none"
    And the property "ready" of "root" is false
    And the log has no warning matching "hello|WorkerScript|source"

  Scenario: A new source runs a fresh script, after what was sent before it
    Given the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string replies: ""
          property var worker: WorkerScript {
              id: script
              source: "echo.js"
              onMessage: (answer) => root.replies += answer.echo + answer.count + " "
          }
          function send(text) { script.sendMessage(text) }
          function sendAndSwitch(text) { script.sendMessage(text); script.source = "again.js" }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with "a"
    And the method "sendAndSwitch" of "root" is called with "b"
    And the method "send" of "root" is called with "c"
    And 300 milliseconds pass
    And the method "send" of "root" is called with "d"
    And 300 milliseconds pass
    Then the property "replies" of "root" is "a1 b2 again c1 again d2 "

  Scenario: A slow old script's answers still come before the new source's
    Given the file "slow-echo.js":
      """js
      WorkerScript.onMessage = function (message) {
          if (message === "slow") {
              const until = Date.now() + 100
              while (Date.now() < until) {}
          }
          WorkerScript.sendMessage({ echo: message, count: 0 })
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string replies: ""
          property var worker: WorkerScript {
              id: script
              source: "slow-echo.js"
              onMessage: (answer) => root.replies += answer.echo + " "
          }
          function send(text) { script.sendMessage(text) }
          function sendAndSwitch(text) { script.sendMessage(text); script.source = "again.js" }
      }
      """
    When 300 milliseconds pass
    And the method "sendAndSwitch" of "root" is called with "slow"
    And the method "send" of "root" is called with "c"
    And 300 milliseconds pass
    Then the property "replies" of "root" is "slow again c "

  Scenario: A new source turns ready only after the old script's last answer
    Given the file "slow-echo.js":
      """js
      WorkerScript.onMessage = function (message) {
          const until = Date.now() + 200
          while (Date.now() < until) {}
          WorkerScript.sendMessage({ echo: message, count: 0 })
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string events: ""
          property var worker: WorkerScript {
              id: script
              source: "slow-echo.js"
              onReadyChanged: root.events += "ready " + script.ready + ", "
              onMessage: (answer) => root.events += answer.echo + ", "
          }
          function sendAndSwitch(text) { script.sendMessage(text); script.source = "again.js" }
      }
      """
    When 300 milliseconds pass
    And the method "sendAndSwitch" of "root" is called with "slow"
    And 50 milliseconds pass
    Then the property "events" of "root" is "ready true, ready false, "
    When 400 milliseconds pass
    Then the property "events" of "root" is "ready true, ready false, slow, ready true, "

  Scenario: An exception in the handler is logged and the next message is answered
    Given the file "throws.js":
      """js
      WorkerScript.onMessage = function (message) {
          if (message === "boom") throw new Error("boom")
          if (message === "null") null.x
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
              source: "throws.js"
              onMessage: (answer) => root.reply = answer
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with "boom"
    And the method "send" of "root" is called with "null"
    And the method "send" of "root" is called with "after"
    And 300 milliseconds pass
    Then the log has a warning matching "throws\.js:2: Error: boom"
    And the log has a warning matching "throws\.js:3: TypeError: .*null"
    And the property "reply" of "root" is "ok after"

  Scenario Outline: A script that cannot start is logged, is ready, and answers nothing (<case>)
    Given the file "broken.js":
      """js
      <script>
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage("answered") }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: "none"
          property bool ready: script.ready
          property var worker: WorkerScript {
              id: script
              source: "<source>"
              onMessage: (answer) => root.reply = answer
          }
          function send(text) { script.sendMessage(text) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with "hello"
    And 300 milliseconds pass
    Then the log has a warning matching "<warning>"
    And the property "ready" of "root" is true
    And the property "reply" of "root" is "none"

    Examples:
      | case             | source     | script                       | warning                           |
      | syntax error     | broken.js  | var x = (1                   | broken[.]js:2:[0-9]+: SyntaxError |
      | throw at the top | broken.js  | throw new Error("top level") | broken[.]js:1: Error: top level   |
      | missing file     | missing.js | var fine = 1                 | missing[.]js                      |

  Scenario Outline: A message is copied to the worker: <value>
    Given the file "describe.js":
      """js
      function describe(v) {
          if (v === undefined) return "undefined"
          if (v === null) return "null"
          if (typeof v !== "object") return typeof v + ":" + String(v)
          if (Array.isArray(v)) return "array[" + v.length + "]:" + v.map(describe).join(",")
          if (v instanceof Date) return "date:" + v.getTime()
          if (v instanceof RegExp) return "regexp:/" + v.source + "/" + v.flags
          return "object{" + Object.keys(v).map(function (k) { return k + "=" + describe(v[k]) }).join(",") + "}"
      }
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(describe(message.value)) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string seen: ""
          property url link: "https://example.com/a"
          property var worker: WorkerScript {
              id: script
              source: "describe.js"
              onMessage: (answer) => root.seen = answer
          }
          function send() { script.sendMessage({ value: <value> }) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "seen" of "root" is "<seen>"

    Examples: what JSON has is kept, keys in the order JavaScript gives them
      | value                                         | seen                                                                     |
      | 42                                            | number:42                                                                |
      | 1.5                                           | number:1.5                                                               |
      | "héllo"                                       | string:héllo                                                             |
      | true                                          | boolean:true                                                             |
      | null                                          | null                                                                     |
      | undefined                                     | undefined                                                                |
      | NaN                                           | number:NaN                                                               |
      | -Infinity                                     | number:-Infinity                                                         |
      | ({ z: 1, a: 2, m: 3 })                        | object{z=number:1,a=number:2,m=number:3}                                 |
      | ({ b: 1, "2": 2, a: 3, "1": 4 })              | object{1=number:4,2=number:2,b=number:1,a=number:3}                      |
      | ({ a: [1, { b: [2, 3] }], c: { d: null } })   | object{a=array[2]:number:1,object{b=array[2]:number:2,number:3},c=object{d=null}} |
      | [1, , 3]                                      | array[3]:number:1,undefined,number:3                                     |
      | ({ a: undefined, b: 1 })                      | object{a=undefined,b=number:1}                                           |

    Examples: dates and regular expressions stay what they are
      | value                                         | seen                                                                     |
      | new Date(86400000)                            | date:86400000                                                            |
      | /ab+c/gi                                      | regexp:/ab+c/gi                                                          |

    Examples: functions and QML objects are not copied
      | value                                         | seen                                                                     |
      | function () { return 1 }                      | undefined                                                                |
      | ({ a: 1, f: function () {} })                 | object{a=number:1,f=undefined}                                           |
      | [1, function () {}, root]                     | array[3]:number:1,undefined,undefined                                    |
      | root                                          | undefined                                                                |

    Examples: anything else is a plain object of its own string-keyed properties
      | value                                                                   | seen                                     |
      | new Map([[1, 2]])                                                       | object{}                                 |
      | new Set([1])                                                            | object{}                                 |
      | new ArrayBuffer(4)                                                      | object{}                                 |
      | new Number(5)                                                           | object{}                                 |
      | new Uint8Array([1, 2])                                                  | object{0=number:1,1=number:2}            |
      | Object.defineProperty({ shown: 2 }, "hidden", { value: 1 })             | object{shown=number:2,hidden=number:1}   |
      | ({ get g() { return 7 }, n: 1 })                                        | object{g=number:7,n=number:1}            |
      | Object.assign([1, 2], { extra: "x" })                                   | array[2]:number:1,number:2               |
      | ({ [Symbol("s")]: 1, k: 2 })                                            | object{k=number:2}                       |
      | Object.create({ inherited: 1 }, { own: { value: 2, enumerable: true } }) | object{own=number:2}                     |
      | Qt.point(1, 2)                                                          | object{x=number:1,y=number:2}            |
      | Qt.size(3, 4)                                                           | object{width=number:3,height=number:4}   |
      | Qt.rect(1, 2, 3, 4)                                                     | object{x=number:1,y=number:2,width=number:3,height=number:4,left=number:1,right=number:4,top=number:2,bottom=number:6} |

    # qml6 gives a url `{}`; a script of Ljós holds a url as its text, and the copy keeps it.
    @qt-diverges
    Examples: a url is its text
      | value     | seen                         |
      | root.link | string:https://example.com/a |

  Scenario: A list property is an object of its indices, sent whole or inside a value
    Given the file "lists.js":
      """js
      function describe(v) {
          if (v === undefined) return "undefined"
          if (typeof v !== "object") return typeof v + ":" + String(v)
          if (Array.isArray(v)) return "array[" + v.length + "]"
          return "object{" + Object.keys(v).map(function (k) { return k + "=" + describe(v[k]) }).join(",") + "}"
      }
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(describe(message)) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string seen: ""
          property list<int> ints: [1, 2, 3]
          property list<QtObject> objs: [QtObject {}, QtObject {}]
          property var worker: WorkerScript {
              id: script
              source: "lists.js"
              onMessage: (answer) => root.seen += answer + ";"
          }
          function send() {
              script.sendMessage(root.ints)
              script.sendMessage(root.objs)
              script.sendMessage({ i: root.ints, o: root.objs })
          }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "seen" of "root" is "object{0=number:1,1=number:2,2=number:3};object{0=undefined,1=undefined,length=number:2};object{i=object{0=number:1,1=number:2,2=number:3},o=object{0=undefined,1=undefined,length=number:2}};"

  Scenario: Every answer of a flood comes back, in order
    Given the file "flood.js":
      """js
      WorkerScript.onMessage = function (count) {
          for (let i = 0; i < count; i++) WorkerScript.sendMessage(i)
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int answered: 0
          property bool inOrder: true
          property var worker: WorkerScript {
              id: script
              source: "flood.js"
              onMessage: (i) => { if (i !== root.answered) root.inOrder = false; root.answered += 1 }
          }
          function send(count) { script.sendMessage(count) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with 5000
    And 1000 milliseconds pass
    Then the property "answered" of "root" is 5000
    And the property "inOrder" of "root" is true

  Scenario: An answer is copied back by the same rules
    Given the file "back.js":
      """js
      WorkerScript.onMessage = function () {
          WorkerScript.sendMessage({ when: new Date(0), match: /x/g, run: function () {}, n: NaN })
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string seen: ""
          property var worker: WorkerScript {
              id: script
              source: "back.js"
              onMessage: (a) => root.seen = [a.when instanceof Date, a.match instanceof RegExp,
                                             a.match.flags, typeof a.run, a.n].join(" ")
          }
          function send() { script.sendMessage(0) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "seen" of "root" is "true true g undefined NaN"

  Scenario: An Error is copied as a plain object of its stack, place and message
    Given the file "error.js":
      """js
      WorkerScript.onMessage = function (message) {
          const e = message.error
          WorkerScript.sendMessage([Object.keys(e).join(","), e.message, e.code,
                                    typeof e.lineNumber, typeof e.stack, e instanceof Error].join(" "))
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string seen: ""
          property var worker: WorkerScript {
              id: script
              source: "error.js"
              onMessage: (answer) => root.seen = answer
          }
          function send() { script.sendMessage({ error: Object.assign(new Error("boom"), { code: 7 }) }) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "seen" of "root" is "stack,fileName,lineNumber,message,code boom 7 number string false"

  Scenario: The worker's Qt makes points, sizes and rects
    Given the file "values.js":
      """js
      function describe(v) {
          return "object{" + Object.keys(v).map(function (k) { return k + "=" + v[k] }).join(",") + "}"
      }
      WorkerScript.onMessage = function () {
          WorkerScript.sendMessage([describe(Qt.rect(1, 2, 3, 4)), describe(Qt.size(3, 4)),
                                    String(Qt.point(1, 2)), String(Qt.size(3, 4)),
                                    String(Qt.rect(1, 2, 3, 4))].join(" | "))
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string seen: ""
          property var worker: WorkerScript {
              id: script
              source: "values.js"
              onMessage: (answer) => root.seen = answer
          }
          function send() { script.sendMessage(0) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "seen" of "root" is "object{x=1,y=2,width=3,height=4,left=1,right=4,top=2,bottom=6} | object{width=3,height=4} | QPointF(1, 2) | QSizeF(3, 4) | QRectF(1, 2, 3, 4)"

  Scenario: The worker runs promise jobs and has no timers
    Given the file "jobs.js":
      """js
      WorkerScript.onMessage = function () {
          Promise.resolve(typeof setTimeout).then(function (kind) {
              WorkerScript.sendMessage("setTimeout is " + kind)
          })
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
              source: "jobs.js"
              onMessage: (answer) => root.reply = answer
          }
          function send() { script.sendMessage(0) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called
    And 300 milliseconds pass
    Then the property "reply" of "root" is "setTimeout is undefined"

  Scenario: An .mjs source is a module that imports another
    Given the file "helper.mjs":
      """js
      export function twice(x) { return x * 2 }
      """
    And the file "doubler.mjs":
      """js
      import { twice } from "./helper.mjs"
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(twice(message)) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int reply: 0
          property var worker: WorkerScript {
              id: script
              source: "doubler.mjs"
              onMessage: (answer) => root.reply = answer
          }
          function send(n) { script.sendMessage(n) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with 21
    And 300 milliseconds pass
    Then the property "reply" of "root" is 42

  # Qt 6.12.1 runs every `.js` source as a script, so one that imports logs a
  # SyntaxError and answers nothing. Ljós tells a module by its syntax, as
  # Node does, as it does for a `.js` file a QML file imports (#1472).
  @qt-diverges
  Scenario: A .js source that imports is a module
    Given the file "helper.js":
      """js
      export function twice(x) { return x * 2 }
      """
    And the file "doubler.js":
      """js
      import { twice } from "./helper.js"
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(twice(message)) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int reply: 0
          property var worker: WorkerScript {
              id: script
              source: "doubler.js"
              onMessage: (answer) => root.reply = answer
          }
          function send(n) { script.sendMessage(n) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with 21
    And 300 milliseconds pass
    Then the property "reply" of "root" is 42
    And the log has no warnings

  # A module is strict, so the assignment to the undeclared `factor` would
  # throw there; it runs only as the sloppy script the file still is.
  Scenario: A .js source that only names import and export in text is a script
    Given the file "doubler.js":
      """js
      // import { twice } from "./helper.js" would make this a module
      var note = "export default twice"
      factor = 2
      WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(message * factor) }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property int reply: 0
          property var worker: WorkerScript {
              id: script
              source: "doubler.js"
              onMessage: (answer) => root.reply = answer
          }
          function send(n) { script.sendMessage(n) }
      }
      """
    When 300 milliseconds pass
    And the method "send" of "root" is called with 21
    And 300 milliseconds pass
    Then the property "reply" of "root" is 42
    And the log has no warnings

  Scenario: A worker destroyed while its script works sends nothing back
    Given the file "slow.js":
      """js
      WorkerScript.onMessage = function (message) {
          var end = Date.now() + 300
          while (Date.now() < end) { }
          WorkerScript.sendMessage("done")
      }
      """
    And the QML:
      """qml
      import QtQml
      QtObject {
          id: root
          objectName: "root"
          property string reply: "none"
          property var made: null
          property Component maker: Component {
              WorkerScript { source: "slow.js"; onMessage: (answer) => root.reply = answer }
          }
          function start() { made = maker.createObject(root); made.sendMessage(0) }
          function drop() { made.destroy() }
      }
      """
    When the method "start" of "root" is called
    And 100 milliseconds pass
    And the method "drop" of "root" is called
    And 600 milliseconds pass
    Then the property "reply" of "root" is "none"
    And the log has no warning matching "slow[.]js|done|WorkerScript"

  # A ListModel crosses as `undefined` for now: the model shared with a worker is not built.
  @backlog
  Scenario Outline: A ListModel the worker changes shows its rows after sync() (<when>)
    Given the file "fill.js":
      """js
      WorkerScript.onMessage = function (message) {
          message.model.append({ name: "from the worker" })
          if (message.sync) message.model.sync()
      }
      """
    And the QML:
      """qml
      import QtQml
      import QtQml.Models
      QtObject {
          id: root
          objectName: "root"
          property ListModel rows: ListModel { ListElement { name: "first" } }
          property int count: rows.count
          property var worker: WorkerScript { id: script; source: "fill.js" }
          function fill(sync) { script.sendMessage({ model: root.rows, sync: sync }) }
      }
      """
    When 300 milliseconds pass
    And the method "fill" of "root" is called with <sync>
    And 300 milliseconds pass
    Then the property "count" of "root" is <count>

    Examples:
      | when           | sync  | count |
      | synced         | true  | 2     |
      | never synced   | false | 1     |

  # A worker's thread runs on the machine's time and a scenario's clock does not, so a step
  # that lets time pass gives the workers up to as much of the machine's (#2036).
  Rule: What a worker is sent as time passes is answered in that time

    Background:
      Given the file "slow.js":
        """js
        WorkerScript.onMessage = function (n) {
          const until = Date.now() + 300
          while (Date.now() < until) { }
          WorkerScript.sendMessage(n * 2)
        }
        """

    @qt-parity
    Scenario: What a timer sends a worker in the middle of a wait is answered in it
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int shown: 0
          WorkerScript { id: worker; source: "slow.js"; onMessage: (n) => root.shown = n }
          Timer { interval: 100; running: true; onTriggered: worker.sendMessage(4) }
        }
        """
      When 3000 milliseconds pass
      Then the property "shown" of "root" is 8

    # The worker is at work all the while, so each stop of the clock is one with a worker
    # to wait for. What the scene asked for is not taken back by the wait.
    @ljos-only
    Scenario: A press is held as long while a worker is at work
      Given the file "endless.js":
        """js
        WorkerScript.onMessage = function (n) { for (;;) { } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          width: 100; height: 100
          WorkerScript { id: worker; source: "endless.js" }
          Component.onCompleted: worker.sendMessage(4)
          TapHandler { id: tap; objectName: "tap"; longPressThreshold: 10 }
          Rectangle { width: tap.timeHeld * 100 + 1; height: 10 }
        }
        """
      When the user presses the pointer at 50, 50
      And 300 milliseconds pass
      Then the property "timeHeld" of "tap" is at least 0.2
