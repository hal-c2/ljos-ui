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

  @ljos-only
  Rule: Code compiled ahead of time calls it

    Background:
      Given the files are compiled ahead of time
      And the compiled code cross-check is off

    Scenario Outline: The object that <method> makes has the properties it was given
      When "Main.qml" is loaded
      And the method "<method>" of "root" is called
      Then the property "n" of "<object>" is <n>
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

    Scenario: A worker is sent the fields, and an array in them as an array
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "send" of "root" is called
      And 300 milliseconds pass
      Then the property "answer" of "root" is "true {'list':[1,2],'rec':{'a':[3]},'recs':[{'n':1}]}"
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

    Scenario: A worker is sent the fields, and an array in them as an array
      When "Main.qml" is loaded
      And 300 milliseconds pass
      And the method "send" of "root" is called
      And 300 milliseconds pass
      Then the property "answer" of "root" is "true {'list':[1,2],'rec':{'a':[3]},'recs':[{'n':1}]}"
