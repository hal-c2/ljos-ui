# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://github.com/hal-c2/ljos-ui/issues/1744
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A plain value a state gives a property that cannot take it
  A value written out under `target:`, and one an `explicit` change works out once, are held as
  variants. A property that cannot be made of one keeps what it has, without a word.

  Scenario Outline: <type> given <value>, <how>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property <type> p: <own>
        states: State { name: "s"; PropertyChanges { target: root; <change> } }
        property string seen
        function run() { state = "s"; seen = "" + p; state = ""; seen += " " + p }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen> <own>"
    And the log has no warnings

    Examples:
      | how         | type | own  | value    | change                       | seen     |
      | written out | real | 1    | x        | p: "x"                       | 1        |
      | written out | real | 1    | no text  | p: ""                        | 1        |
      | written out | real | 1    | 0x10     | p: "0x10"                    | 1        |
      | written out | real | 1    | 7.6      | p: "7.6"                     | 7.6      |
      | written out | real | 1    | inf      | p: "inf"                     | Infinity |
      | written out | int  | 1    | x        | p: "x"                       | 1        |
      | written out | int  | 1    | 7.6      | p: "7.6"                     | 8        |
      | written out | bool | true | 0        | p: "0"                       | false    |
      | written out | bool | true | FALSE    | p: "FALSE"                   | false    |
      | explicit    | real | 1    | x        | explicit: true; p: "x" + ""  | 1        |
      | explicit    | real | 1    | an array | explicit: true; p: [1, 2]    | 1        |
      | explicit    | real | 1    | an object | explicit: true; p: ({a: 1}) | 1        |
      | explicit    | int  | 1    | x        | explicit: true; p: "x" + ""  | 1        |
      | explicit    | int  | 1    | an array | explicit: true; p: [1, 2]    | 1        |
      | explicit    | bool | true | false    | explicit: true; p: "false" + "" | false |
      | explicit    | bool | true | an array | explicit: true; p: []        | true     |

  Scenario: A binding that gives text still makes a real NaN
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real p: 1
        property string text: "x"
        states: State { name: "s"; PropertyChanges { target: root; p: root.text } }
        property string seen
        function run() { state = "s"; seen = "" + p; state = ""; seen += " " + p }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "NaN 1"

  Scenario Outline: A member of a <type> given <value>, <how>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property point spot: Qt.point(1, 2)
        Text { id: label; font.pixelSize: 12; font.bold: true }
        states: State { name: "s"; PropertyChanges { target: <of>; <change> } }
        property string seen
        function run() { state = "s"; seen = "" + <read>; state = ""; seen += " " + <read> }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"
    And the log has no warnings

    Examples:
      | how         | type  | of    | value    | change                            | read                 | seen       |
      | written out | point | root  | x        | spot.x: "x"                       | spot.x               | 1 1        |
      | written out | point | root  | no text  | spot.x: ""                        | spot.x               | 1 1        |
      | written out | point | root  | 7.5      | spot.x: "7.5"                     | spot.x               | 7.5 1      |
      | written out | font  | label | x        | font.pixelSize: "x"               | label.font.pixelSize | 12 12      |
      | written out | font  | label | 20       | font.pixelSize: "20"              | label.font.pixelSize | 20 12      |
      | written out | font  | label | false    | font.bold: "false"                | label.font.bold      | false true |
      | explicit    | point | root  | x        | explicit: true; spot.x: "x" + ""  | spot.x               | 1 1        |
      | explicit    | point | root  | an array | explicit: true; spot.x: [1, 2]    | spot.x               | 1 1        |

  Scenario Outline: A <type> given text that is none
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property <type> p: <own>
        states: State { name: "s"; PropertyChanges { target: root; p: "x" } }
        property string seen
        function run() { state = "s"; seen = "" + p; state = ""; seen += " " + p }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen> <seen>"
    And the log has no warnings

    Examples:
      | type  | own                 | seen               |
      | point | Qt.point(1, 2)      | QPointF(1, 2)      |
      | size  | Qt.size(1, 2)       | QSizeF(1, 2)       |
      | rect  | Qt.rect(1, 2, 3, 4) | QRectF(1, 2, 3, 4) |

  Scenario Outline: A whole <type> given <value>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property <type> p: <own>
        states: State { name: "s"; PropertyChanges { target: root; p: <value> } }
        property string seen
        function run() { state = "s"; seen = "" + p; state = ""; seen += " " + p }
      }
      """
    When the method "run" of "root" is called
    Then the property "seen" of "root" is "<seen>"

    Examples:
      | type     | own                 | value    | seen                                  |
      | point    | Qt.point(1, 2)      | 5        | QPointF(1, 2) QPointF(1, 2)           |
      | point    | Qt.point(1, 2)      | true     | QPointF(1, 2) QPointF(1, 2)           |
      | point    | Qt.point(1, 2)      | null     | QPointF(0, 0) QPointF(1, 2)           |
      | point    | Qt.point(1, 2)      | ({x: 7}) | QPointF(7, 0) QPointF(1, 2)           |
      | size     | Qt.size(1, 2)       | 5        | QSizeF(1, 2) QSizeF(1, 2)             |
      | rect     | Qt.rect(1, 2, 3, 4) | 5        | QRectF(1, 2, 3, 4) QRectF(1, 2, 3, 4) |
      | vector2d | Qt.vector2d(1, 2)   | true     | QVector2D(1, 2) QVector2D(1, 2)       |
