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
    And the file "helpers.mjs":
      """js
      export function through(l) { return l }
      """
    And the file "Handlers.qml":
      """qml
      import QtQuick
      import "helpers.mjs" as Helpers

      Item {
        id: root
        objectName: "root"
        property int n: 3
        property var seen: ""
        property list<int> ints: [1, 2]; property list<real> reals: [1, 2]
        signal ping(string what); signal told(var l)
        function go(what) { ping(what) }
        function pass(l) { script.sendMessage(l) }
        function same(l) { return l }
        onTold: (l) => script.sendMessage(l)
        onPing: (what) => {
          if (what === "ints") script.sendMessage(root.ints)
          else if (what === "reals") script.sendMessage(root.reals)
          else if (what === "passed") pass(root.ints)
          else if (what === "returned") script.sendMessage(same(root.ints))
          else if (what === "told") root.told(root.ints)
          else if (what === "helped") script.sendMessage(Helpers.through(root.ints))
          else if (what === "made") pass([root.n, 2])
        }
        WorkerScript { id: script; source: "describe.js"; onMessage: (m) => root.seen = m }
      }
      """
    And the file "Kept.qml":
      """qml
      import QtQuick

      Item {
        id: root
        objectName: "root"
        property var seen: ""; property var held; property var old; property var heldAny: any
        property list<int> ints: [1, 2]; property list<var> any: [1, "b"]
        signal ping(string what); signal told(var l); signal kept(var l); signal late(var l)
        function go(what) { ping(what) }
        onTold: (l) => script.sendMessage(l)
        onKept: (l) => { root.held = l; script.sendMessage(root.held) }
        onLate: (l) => { root.ints = [9]; root.old = l }
        onOldChanged: script.sendMessage(root.old)
        onPing: (what) => {
          if (what === "held") { root.held = root.ints; script.sendMessage(root.held) }
          else if (what === "kept") root.kept(root.ints)
          else if (what === "late") root.late(root.ints)
          else if (what === "any") script.sendMessage(root.any)
          else if (what === "heldAny") script.sendMessage(root.heldAny)
          else if (what === "toldAny") root.told(root.any)
        }
        WorkerScript { id: script; source: "describe.js"; onMessage: (m) => root.seen = m }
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

    Scenario Outline: What a handler of <file> sends for "<what>" arrives as <seen>
      When "<file>" is loaded
      And 300 milliseconds pass
      And the method "go" of "root" is called with "<what>"
      And 300 milliseconds pass
      Then the property "seen" of "root" is "<seen>"

      Examples: a list property, straight and through a function, a signal or a module
        | file         | what     | seen      |
        | Handlers.qml | ints     | {0:1 1:2} |
        | Handlers.qml | reals    | {0:1 1:2} |
        | Handlers.qml | passed   | {0:1 1:2} |
        | Handlers.qml | returned | {0:1 1:2} |
        | Handlers.qml | told     | {0:1 1:2} |
        | Handlers.qml | helped   | {0:1 1:2} |

      Examples: what a var was given of it, also after the property changed
        | file     | what    | seen      |
        | Kept.qml | held    | {0:1 1:2} |
        | Kept.qml | kept    | {0:1 1:2} |
        | Kept.qml | late    | {0:1 1:2} |
        | Kept.qml | any     | {0:1 1:b} |
        | Kept.qml | heldAny | {0:1 1:b} |
        | Kept.qml | toldAny | {0:1 1:b} |

      Examples: an array
        | file         | what | seen  |
        | Handlers.qml | made | [3 2] |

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

    Scenario Outline: What a handler of <file> sends for "<what>" arrives as <seen>
      When "<file>" is loaded
      And 300 milliseconds pass
      And the method "go" of "root" is called with "<what>"
      And 300 milliseconds pass
      Then no compiled code has fallen back to a script
      And the file "<file>" ran compiled code
      And the property "seen" of "root" is "<seen>"

      Examples: a list property, straight and through a function, a signal or a module
        | file         | what     | seen      |
        | Handlers.qml | ints     | {0:1 1:2} |
        | Handlers.qml | reals    | {0:1 1:2} |
        | Handlers.qml | passed   | {0:1 1:2} |
        | Handlers.qml | returned | {0:1 1:2} |
        | Handlers.qml | told     | {0:1 1:2} |
        | Handlers.qml | helped   | {0:1 1:2} |

      Examples: what a var was given of it, also after the property changed
        | file     | what    | seen      |
        | Kept.qml | held    | {0:1 1:2} |
        | Kept.qml | kept    | {0:1 1:2} |
        | Kept.qml | late    | {0:1 1:2} |
        | Kept.qml | any     | {0:1 1:b} |
        | Kept.qml | heldAny | {0:1 1:b} |
        | Kept.qml | toldAny | {0:1 1:b} |

      Examples: an array
        | file         | what | seen  |
        | Handlers.qml | made | [3 2] |
