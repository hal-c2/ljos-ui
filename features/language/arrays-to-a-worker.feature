# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html#sendMessage-method
#   https://doc.qt.io/qt-6/qtqml-typesystem-sequencetypes.html
#   docs/ARCHITECTURE.md section 5.4 (code compiled ahead of time)
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: An array sent to a WorkerScript is an array there
  `sendMessage` copies an array as an array, the whole message as well as one
  inside it. A `list<>` property is no array: the worker is given an object of
  its indices (worker-script.feature).

  Background:
    Given the file "describe.js":
      """js
      function describe(v) {
        if (v === undefined) return "undefined"
        if (v === null) return "null"
        if (typeof v !== "object") return String(v)
        if (Array.isArray(v)) return "[" + v.map(describe).join(" ") + "]"
        return "{" + Object.keys(v).map(function (k) { return k + ":" + describe(v[k]) }).join(" ") + "}"
      }
      WorkerScript.onMessage = function (m) {
        if (m === "none") WorkerScript.sendMessage([])
        else if (m === "deep") WorkerScript.sendMessage([["a", 1], [], [[2]]])
        else WorkerScript.sendMessage(describe(m))
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick

      Item {
        id: root
        objectName: "root"
        property int n: 3
        property var got: ""
        property string seen: Array.isArray(got) ? "array " + JSON.stringify(got).replace(/"/g, "'") : got
        property list<int> ints: [1, 2]; property var held: [5, 6]
        property var copy: ints; property var chosen: n > 0 ? ints : []
        WorkerScript { id: script; source: "describe.js"; onMessage: (m) => root.got = m }
        function literal() { script.sendMessage(["a", n]) }
        function nested() { script.sendMessage([[n], [], { deep: [n] }]) }
        function empty() { script.sendMessage([]) }
        function holding() { script.sendMessage(held) }
        function sliced() { script.sendMessage(ints.slice()) }
        function spread() { script.sendMessage([...ints, n]) }
        function pushed() { const all = []; all.push(n); script.sendMessage(all) }
        function list() { script.sendMessage(ints) }
        function listNamed() { const l = ints; script.sendMessage(l) }
        function listCopied() { script.sendMessage(copy) }
        function listChosen() { script.sendMessage(chosen) }
        function backNone() { script.sendMessage("none") }
        function backDeep() { script.sendMessage("deep") }
      }
      """

  @qt-parity
  Rule: A script sends it

    Scenario Outline: What <method> sends arrives as <seen>
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "<method>" of "root" is called
      And 300 milliseconds pass
      Then the property "seen" of "root" is "<seen>"

      Examples: an array
        | method  | seen                |
        | literal | [a 3]               |
        | nested  | [[3] [] {deep:[3]}] |
        | empty   | []                  |
        | holding | [5 6]               |
        | sliced  | [1 2]               |
        | spread  | [1 2 3]             |
        | pushed  | [3]                 |

      Examples: a list property, and what a var was given of it
        | method     | seen      |
        | list       | {0:1 1:2} |
        | listNamed  | {0:1 1:2} |
        | listCopied | {0:1 1:2} |
        | listChosen | {0:1 1:2} |

      Examples: an array the worker sends back
        | method   | seen                     |
        | backNone | array []                 |
        | backDeep | array [['a',1],[],[[2]]] |

  @ljos-only
  Rule: Code compiled ahead of time sends it

    Background:
      Given the files are compiled ahead of time
      And the compiled code cross-check is off

    Scenario Outline: What <method> sends arrives as <seen>
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "<method>" of "root" is called
      And 300 milliseconds pass
      Then no compiled code has fallen back to a script
      And the file "Main.qml" ran compiled code
      And the property "seen" of "root" is "<seen>"

      Examples: an array
        | method  | seen                |
        | literal | [a 3]               |
        | nested  | [[3] [] {deep:[3]}] |
        | empty   | []                  |
        | holding | [5 6]               |
        | sliced  | [1 2]               |
        | spread  | [1 2 3]             |
        | pushed  | [3]                 |

      Examples: what a var was given of a list property
        | method     | seen      |
        | listCopied | {0:1 1:2} |
        | listChosen | {0:1 1:2} |

      Examples: an array the worker sends back
        | method   | seen                     |
        | backNone | array []                 |
        | backDeep | array [['a',1],[],[[2]]] |

    Scenario Outline: What <method> sends arrives as <seen>, and a script sends it
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "<method>" of "root" is called
      And 300 milliseconds pass
      Then the property "seen" of "root" is "<seen>"

      Examples: the list property itself, which a function leaves to its script
        | method    | seen      |
        | list      | {0:1 1:2} |
        | listNamed | {0:1 1:2} |
