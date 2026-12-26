# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#incubateObject-method
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#attached-properties-and-attached-signal-handlers
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The type that attaches in a dotted name given to createObject and incubateObject
  `"Layout.preferredWidth"` among the initial properties of createObject names a type, as the
  declaration does. It is a type that the file of the script or the component's own file imports:
  one that only another file of the application imports is not found, and no object is made.
  incubateObject asks the file of the script alone, and makes the object without what it did not
  find.

  Scenario Outline: <who> imports the type for createObject
    Given the file "Cell.qml":
      """qml
      import QtQuick
      <component>
      Item { }
      """
    And the QML:
      """qml
      import QtQuick
      <script>
      Item {
        id: root; objectName: "root"
        property string got
        function make(name) {
          const o = Qt.createComponent("Cell.qml").createObject(root, { [name]: 40 })
          got = o === null ? "nothing" : "made"
        }
      }
      """
    When the method "make" of "root" is called with "<name>"
    Then the property "got" of "root" is "<got>"

    Examples:
      | who                   | component              | script                      | name                    | got     |
      | The script's file     |                        | import QtQuick.Layouts      | Layout.preferredWidth   | made    |
      | The component's file  | import QtQuick.Layouts |                             | Layout.preferredWidth   | made    |
      | Under a name, a file  |                        | import QtQuick.Layouts as L | L.Layout.preferredWidth | made    |
      | Under a name, neither |                        | import QtQuick.Layouts as L | Layout.preferredWidth   | nothing |
      | Neither file          |                        |                             | Layout.preferredWidth   | nothing |

  Scenario Outline: <who> imports the type for incubateObject
    Given the file "Cell.qml":
      """qml
      import QtQuick
      <component>
      Item { }
      """
    And the QML:
      """qml
      import QtQuick
      <script>
      Item {
        id: root; objectName: "root"
        property bool made
        function make(name) {
          const o = Qt.createComponent("Cell.qml").incubateObject(root, { [name]: 40 }, Qt.Synchronous)
          made = o.object !== null
        }
      }
      """
    When the method "make" of "root" is called with "<name>"
    Then the property "made" of "root" is true
    And the log has <warnings> warnings matching "Cannot resolve property"

    Examples:
      | who                   | component              | script                      | name                    | warnings |
      | The script's file     |                        | import QtQuick.Layouts      | Layout.preferredWidth   | 0        |
      | The component's file  | import QtQuick.Layouts |                             | Layout.preferredWidth   | 1        |
      | Under a name, a file  |                        | import QtQuick.Layouts as L | L.Layout.preferredWidth | 0        |
      | Under a name, neither |                        | import QtQuick.Layouts as L | Layout.preferredWidth   | 1        |
      | Neither file          |                        |                             | Layout.preferredWidth   | 1        |

  # Verified on Qt 6.12.1, and on Qt 6.11.2 but for createObject, which makes the object
  # there without what it did not find.
  Rule: The file of the script is the one that the running function is written in

    Scenario Outline: A function that <what> calls later asks its own file
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "echo.js":
        """js
        WorkerScript.onMessage = function (n) { WorkerScript.sendMessage(n) }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root; objectName: "root"
          property var cell: Qt.createComponent("Cell.qml")
          property string got
          signal go()
          Timer { id: timer; interval: 10 }
          WorkerScript { id: worker; source: "echo.js" }
          function start() {
            const make = () => {
              const o = cell.createObject(root, { "Layout.preferredWidth": 40 })
              got = o === null ? "nothing" : o.Layout.preferredWidth
            }
            <start>
          }
        }
        """
      When the method "start" of "root" is called
      And 50 milliseconds pass
      Then the property "got" of "root" is "40"

      Examples:
        | what         | start                                               |
        | Qt.callLater | Qt.callLater(make)                                  |
        | a promise    | Promise.resolve().then(make)                        |
        | a signal     | go.connect(make); Qt.callLater(go)                  |
        | a timer      | timer.triggered.connect(make); timer.start()        |
        | a worker     | worker.message.connect(make); worker.sendMessage(1) |

    Scenario Outline: A function of a file that <own> the type, called in one that <other> it
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "Maker.qml":
        """qml
        import QtQuick
        <maker>
        Item {
          property var create: (c, p, d) => c.createObject(p, d)
          property var incubate: (c, p, d) => c.incubateObject(p, d, Qt.Synchronous).object
        }
        """
      And the file "Caller.qml":
        """qml
        import QtQuick
        <caller>
        Item { function call(f, c, p, d) { return f(c, p, d) } }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root; objectName: "root"
          property var cell: Qt.createComponent("Cell.qml")
          property string got
          Maker { id: maker }
          Caller { id: caller }
          function show(o) { return o === null ? "nothing" : o.Layout.preferredWidth }
          function start() {
            const d = { "Layout.preferredWidth": 40 }
            got = [maker.create, maker.incubate].map((f) => show(caller.call(f, cell, root, d))).join()
          }
        }
        """
      When the method "start" of "root" is called
      Then the property "got" of "root" is "<got>"

      Examples:
        | own             | other           | maker                  | caller                 | got        |
        | imports         | does not import | import QtQuick.Layouts |                        | 40,40      |
        | does not import | imports         |                        | import QtQuick.Layouts | nothing,-1 |

    Scenario Outline: A script <script> <finds> "<name>"
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "helper.js":
        """js
        <first>
        function create(c, p, d) { return c.createObject(p, d) }
        function incubate(c, p, d) { return c.incubateObject(p, d, 1).object }
        function load(l, url, d) { l.setSource(url, d); return l.item }
        function later(c, p, d, done) { Qt.callLater(function () { done(c.createObject(p, d)) }) }
        """
      And the file "Asker.qml":
        """qml
        import QtQuick
        <asker>
        import "helper.js" as Helper
        Item {
          Loader { id: loader }
          function made(c, p, d) {
            return [Helper.create(c, p, d), Helper.incubate(c, p, d),
              Helper.load(loader, Qt.resolvedUrl("Cell.qml"), d)]
          }
          function later(c, p, d, done) { Helper.later(c, p, d, done) }
        }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          id: root; objectName: "root"
          property var cell: Qt.createComponent("Cell.qml")
          property string got
          Asker { id: asker }
          function show(o) { return o === null ? "nothing" : o.Layout.preferredWidth }
          function start() {
            const d = { "<name>": 40 }
            got = asker.made(cell, root, d).map(show).join()
            asker.later(cell, root, d, (o) => { got += "," + show(o) })
          }
        }
        """
      When the method "start" of "root" is called
      And 10 milliseconds pass
      Then the property "got" of "root" is "<got>"

      Examples:
        | script                        | finds         | first                        | asker                  | name                    | got                   |
        | whose importer has the type   | finds         |                              | import QtQuick.Layouts | Layout.preferredWidth   | 40,40,40,40           |
        | whose importer lacks the type | does not find |                              |                        | Layout.preferredWidth   | nothing,-1,-1,nothing |
        | that is a library             | does not find | .pragma library              | import QtQuick.Layouts | Layout.preferredWidth   | nothing,-1,-1,nothing |
        | that imports another module   | does not find | .import QtQuick as Q         | import QtQuick.Layouts | Layout.preferredWidth   | nothing,-1,-1,nothing |
        | that imports the module       | does not find | .import QtQuick.Layouts as L | import QtQuick.Layouts | Layout.preferredWidth   | nothing,-1,-1,nothing |
        | that imports the module       | finds         | .import QtQuick.Layouts as L |                        | L.Layout.preferredWidth | 40,40,40,40           |

    Scenario Outline: A script that only a text made into an object imports <finds> <what>
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "helper.js":
        """js
        function ask(c, p, done) {
          const make = function () { done(c.createObject(p, { "Layout.preferredWidth": 40 })) }
          make()
          Qt.callLater(make)
        }
        """
      And the QML:
        """qml
        import QtQuick
        <maker>
        Item {
          id: root; objectName: "root"
          property var cell: Qt.createComponent("Cell.qml")
          property string got
          function show(o, width) { got += (got ? "," : "") + (o === null ? "nothing" : width(o)) }
          function start() {
            Qt.createQmlObject(`
              import QtQuick
              <text>
              import "helper.js" as Helper
              Item {
                Component.onCompleted: Helper.ask(root.cell, root,
                  (o) => root.show(o, (o) => o.Layout.preferredWidth))
              }`, root)
          }
        }
        """
      When the method "start" of "root" is called
      And 10 milliseconds pass
      Then the property "got" of "root" is "<got>"

      Examples:
        | finds         | what                                  | text                   | maker                  | got             |
        | finds         | a type of the text                    | import QtQuick.Layouts |                        | 40,40           |
        | finds         | a type of the text and its maker      | import QtQuick.Layouts | import QtQuick.Layouts | 40,40           |
        | does not find | a type of the file that made the text |                        | import QtQuick.Layouts | nothing,nothing |

    Scenario: An ECMAScript module does not ask the file that imports it
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "helper.mjs":
        """js
        export function create(c, p, d) { return c.createObject(p, d) }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import "helper.mjs" as Helper
        Item {
          id: root; objectName: "root"
          property string got
          function start() {
            const c = Qt.createComponent("Cell.qml")
            got = String(Helper.create(c, root, { "Layout.preferredWidth": 40 }))
          }
        }
        """
      When the method "start" of "root" is called
      Then the property "got" of "root" is "null"

    # Qt has no modules in TypeScript. One has no import line for a type that attaches, so it
    # is given the names of the file that imports it, as a script is.
    @ljos-only
    Scenario: A module in TypeScript asks the file that imports it
      Given the file "Cell.qml":
        """qml
        import QtQuick
        Item { }
        """
      And the file "helper.ts":
        """ts
        type Maker = { createObject(parent: object, values: object): object }
        export function create(c: Maker, p: object, d: object): object { return c.createObject(p, d) }
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        import "helper.ts" as Helper
        Item {
          id: root; objectName: "root"
          property string got
          function start() {
            const c = Qt.createComponent("Cell.qml")
            got = Helper.create(c, root, { "Layout.preferredWidth": 40 }).Layout.preferredWidth
          }
        }
        """
      When the method "start" of "root" is called
      Then the property "got" of "root" is "40"
