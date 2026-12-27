# Sources:
#   https://doc.qt.io/qt-6/qtqml-javascript-expressions.html
#   https://doc.qt.io/qt-6/qtqml-javascript-hostenvironment.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A string written with half of a character
  JavaScript writes a character past U+FFFF as two escapes, "\ud83d\ude00".
  One of them alone is still one character of the string that has it, though
  no text can show it.

  Scenario Outline: <written> is <length> long as <type>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property <type> text: <written>
        property int length: text.length
      }
      """
    Then the property "length" of "root" is <length>

    Examples:
      | type   | written          | length |
      | string | "\\ud83d"        | 1      |
      | string | "a\\ud83db"      | 3      |
      | string | "\\ud83d\\ude00" | 2      |
      | string | `a\\ud83d`       | 2      |
      | var    | "\\ud83d"        | 1      |
      | var    | "\\ude00\\ud83d" | 2      |
      | var    | ["\\ud83d"][0]   | 1      |

  # Written nowhere, but made by a script as it runs.
  Scenario Outline: <made>, a half a script makes, is <length> long as <type>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string face: "😀"
        property <type> text: <made>
        property int length: text.length
      }
      """
    Then the property "length" of "root" is <length>
    And the log has no warnings

    Examples:
      | type   | made                                 | length |
      | var    | face[0]                              | 1      |
      | string | face.charAt(1)                       | 1      |
      | string | String.fromCharCode(0xd83d)          | 1      |
      | string | ("a" + face[0] + face + "b").slice() | 5      |
      | string | face[0] + face[1]                    | 2      |
      | var    | face.split("")[1]                    | 1      |
      | var    | Object.keys({ [face[0]]: 1 })[0]     | 1      |

  Scenario: Half of a character is handed to a function, a signal and an object
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string face: "😀"
        property var halves: face.split("")
        property var named: ({ [face[0] + "k"]: 1 })
        property int inFunction: long(face[0])
        property int inSignal: 0
        property int inList: halves[0].length + halves[1].length
        property int inName: Object.keys(named)[0].length
        signal told(text: string)
        function long(text: string): int { return text.length }
        onTold: text => inSignal = text.length
        Component.onCompleted: {
          told(face[0])
          console.log("a half: [" + face[0] + "]")
        }
      }
      """
    Then the property "inFunction" of "root" is 1
    And the property "inSignal" of "root" is 1
    And the property "inList" of "root" is 2
    And the property "inName" of "root" is 2
    And the log has no warnings

  Scenario: The rest of what a list and an object say is kept
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property var list: ["a\ud83d", "b"]
        property var object: ({ "k": "\ud83dc" })
        property int inList: list[0].length
        property int inObject: object.k.length
        property string last: list[1] + object.k[1]
      }
      """
    Then the property "inList" of "root" is 2
    And the property "inObject" of "root" is 2
    And the property "last" of "root" is "bc"
