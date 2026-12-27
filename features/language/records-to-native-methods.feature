# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#createObject-method
#   https://doc.qt.io/qt-6/qml-qtqml-component.html#incubateObject-method
#   https://doc.qt.io/qt-6/qml-qtquick-loader.html#setSource-method
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html#push-method
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html#sendMessage-method
#   docs/ARCHITECTURE.md section 5.4 (code compiled ahead of time)
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A native method is given the fields of an object literal
  A method that takes an object reads the fields written in it, whether a
  script or code compiled ahead of time calls it.

  Background:
    Given the file "Box.qml":
      """qml
      import QtQuick
      Item {
        property int n: 1
        property var extra: null
        property string deep: extra ? extra.deep.join("+") : ""
        objectName: "box" + n
      }
      """
    And the file "echo.js":
      """js
      WorkerScript.onMessage = function (m) {
        WorkerScript.sendMessage(Array.isArray(m.list) + " " + JSON.stringify(m).replace(/"/g, "'"))
      }
      """
    And the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls

      Item {
        id: root
        objectName: "root"
        width: 200
        height: 200
        property string answer: ""

        Component { id: box; Box {} }
        Loader { id: loader }
        StackView { id: stack; objectName: "stack"; width: 100; height: 100 }
        WorkerScript { id: script; source: "echo.js"; onMessage: (m) => root.answer = m }

        function create() { box.createObject(root, { n: 5, extra: { deep: [1, 2] } }) }
        function incubate() { box.incubateObject(root, { n: 6 }, Qt.Synchronous) }
        function load() { loader.setSource("Box.qml", { n: 7 }) }
        function push() { stack.push(box, { n: 8 }, StackView.Immediate) }
        function pushMany() { stack.push([box, { n: 9 }, box, { n: 10 }], StackView.Immediate) }
        function replace() { stack.replace(box, { n: 11 }, StackView.Immediate) }
        function send() { script.sendMessage({ list: [1, 2], rec: { a: [3] }, recs: [{ n: 1 }] }) }
      }
      """
    And the file "Values.qml":
      """qml
      import QtQuick

      Item {
        id: root
        objectName: "root"

        Component {
          id: values
          Item {
            objectName: "made"
            property point at
            property size area
            property quaternion turn
            property color tint
            property font face
            property string text: [at, area, turn, tint, face.family, face.pixelSize, face.bold].join(" ")
          }
        }

        function create() { values.createObject(root, { at: { x: 1, y: 2 }, area: { width: 4 }, turn: { x: 1 }, tint: { r: 1 }, face: { family: "given", pixelSize: 7, bold: true } }) }
        function incubate() { values.incubateObject(root, { at: { x: 1, y: 2 }, area: { width: 4 }, turn: { x: 1 }, tint: { r: 1 }, face: { family: "given", pixelSize: 7, bold: true } }, Qt.Synchronous) }
      }
      """

  @ljos-only
  Rule: Code compiled ahead of time calls it

    Background:
      Given the files are compiled ahead of time
      And the compiled code cross-check is off

    Scenario Outline: The object that <method> makes has the properties it was given
      When "Main.qml" is loaded
      And the method "<method>" of "root" is called
      Then no compiled code has fallen back to a script
      And the property "n" of "<object>" is <n>
      And the property "deep" of "<object>" is "<deep>"
      And the file "Main.qml" ran compiled code

      Examples:
        | method   | object | n  | deep |
        | create   | box5   | 5  | 1+2  |
        | incubate | box6   | 6  |      |
        | load     | box7   | 7  |      |
        | push     | box8   | 8  |      |
        | pushMany | box10  | 10 |      |
        | replace  | box11  | 11 |      |

    # Issue #2066.
    Scenario Outline: The value types of the object that <method> makes are made of the fields
      When "Values.qml" is loaded
      And the method "<method>" of "root" is called
      Then the property "text" of "made" is "QPointF(1, 2) QSizeF(4, -1) QQuaternion(1, 1, 0, 0) #ff0000 given 7 true"
      And the file "Values.qml" ran compiled code

      Examples:
        | method   |
        | create   |
        | incubate |

    Scenario: A worker is sent the fields, and an array in them as an array
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "send" of "root" is called
      And 300 milliseconds pass
      Then no compiled code has fallen back to a script
      And the property "answer" of "root" is "true {'list':[1,2],'rec':{'a':[3]},'recs':[{'n':1}]}"
      And the file "Main.qml" ran compiled code

  @qt-parity
  Rule: A script calls it

    Scenario Outline: The object that <method> makes has the properties it was given
      When "Main.qml" is loaded
      And the method "<method>" of "root" is called
      Then the property "n" of "<object>" is <n>
      And the property "deep" of "<object>" is "<deep>"

      Examples:
        | method   | object | n  | deep |
        | create   | box5   | 5  | 1+2  |
        | incubate | box6   | 6  |      |
        | load     | box7   | 7  |      |
        | push     | box8   | 8  |      |
        | pushMany | box10  | 10 |      |
        | replace  | box11  | 11 |      |

    # Issue #2066. The same on Qt 6.11.2 and 6.12.1.
    Scenario Outline: The value types of the object that <method> makes are made of the fields
      When "Values.qml" is loaded
      And the method "<method>" of "root" is called
      Then the property "text" of "made" is "QPointF(1, 2) QSizeF(4, -1) QQuaternion(1, 1, 0, 0) #ff0000 given 7 true"

      Examples:
        | method   |
        | create   |
        | incubate |

    Scenario: A worker is sent the fields, and an array in them as an array
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "send" of "root" is called
      And 300 milliseconds pass
      Then the property "answer" of "root" is "true {'list':[1,2],'rec':{'a':[3]},'recs':[{'n':1}]}"
