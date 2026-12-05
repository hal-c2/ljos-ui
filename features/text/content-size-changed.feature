# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#contentWidth-prop
#   https://doc.qt.io/qt-6/qml-qtquick-textedit.html#contentWidth-prop
#   https://doc.qt.io/qt-6/qml-qtquick-textinput.html#contentWidth-prop
#   https://doc.qt.io/qt-6/qtqml-syntax-signals.html#connecting-signals-to-methods-and-signals
# Verified on Qt 6.12.0 (qml6, offscreen); CI compares on 6.11.2.
#
# Qt's Text, TextEdit and TextInput each declare a `contentSizeChanged()`
# signal beside their content sizes; on TextEdit and TextInput it is how
# `contentWidth` and `contentHeight` tell of a change. A page that scrolls
# a TextArea as it fills connects to it from a script.

@qt-parity @api-QtQuick.Text.contentWidth @api-QtQuick.TextEdit.contentWidth
@api-QtQuick.TextInput.contentWidth
Feature: A text tells once that its content size changed
  Text, TextEdit and TextInput, and the controls made of them, have a
  `contentSizeChanged` signal. It is emitted once in the statement that
  changes either content size, whether one moved or both did, and not
  when the content comes out the same size. A handler of it and a
  function a script connects to it both hear it.

  Scenario Outline: <item> tells of a new content size once, inside the change
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 300
        property int heard: 0; property int connected: 0
        property string log: ""
        function told() { return root.heard + " " + root.connected }
        function change() {
          // What the start-up layout told is not counted.
          root.heard = 0
          subject.contentSizeChanged.connect(() => root.connected++)
          root.log = "set " + told()
          subject.text = "Hamburgefonstiv"
          root.log += ", wider " + told()
          subject.text = "Hamburgefonstiv"
          root.log += ", again " + told()
          subject.font.pixelSize = 40
          root.log += ", font " + told()
        }
        <item> { id: subject; text: "hi"; onContentSizeChanged: root.heard++ }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    Then the property "log" of "root" is "set 0 0, wider 1 1, again 1 1, font 2 2"
    When 50 milliseconds pass
    Then the property "heard" of "root" is 2
    And the property "connected" of "root" is 2

    Examples:
      | item      |
      | Text      |
      | Label     |
      | TextEdit  |
      | TextArea  |
      | TextInput |
      | TextField |

  Scenario Outline: <item> tells of a new line once
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"; width: 400; height: 300
        property int heard: 0
        property string log: ""
        function change() {
          root.heard = 0
          subject.text += "\nhi"
          root.log = "taller " + root.heard
        }
        <item> { id: subject; text: "hi"; onContentSizeChanged: root.heard++ }
      }
      """
    When 50 milliseconds pass
    And the method "change" of "root" is called
    Then the property "log" of "root" is "taller 1"
    When 50 milliseconds pass
    Then the property "heard" of "root" is 1

    Examples:
      | item     |
      | Text     |
      | TextEdit |
      | TextArea |
