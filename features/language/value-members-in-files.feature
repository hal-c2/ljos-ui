# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qml-qtpositioning-geocoordinate.html
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html
#   hal-c2/ljos-ui#1710 (a file gave a member of a value something it
#   cannot take, or one it does not have, and loaded)
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a file gives the members of a value
  A value type's members are all known: `font` has a `pixelSize` and
  `point` an `x`. A file that gives a value a member its type does not
  have does not load, nor does one that writes a member as something it
  does not take, a text for a number. It is so wherever the value is
  reached from and whatever is set on it. What a binding comes to is not
  known until it runs, so it is converted then and refuses no file.

  Scenario Outline: A file that gives <type> <what> does not load
    Given the file "Bad.qml":
      """qml
      import QtQuick
      import QtPositioning
      Item {
        property <type> v
        <given>
      }
      """
    And the QML:
      """qml
      import QtQuick
      Loader { objectName: "loader"; source: "Bad.qml" }
      """
    Then the property "status" of "loader" is 3
    And the log has a warning matching "Bad\.qml:5:.*<said>"

    Examples:
      | type          | what                        | given                                              | said                  |
      | font          | a member it does not have   | v.nope: 1                                          | non-existent property |
      | font          | one in a group              | v { nope: 1 }                                      | non-existent property |
      | font          | an animation of such a one  | NumberAnimation on v.nope { to: 1 }                | non-existent property |
      | font          | a Behavior of such a one    | Behavior on v.nope { NumberAnimation { } }         | non-existent property |
      | font          | a handler of a change       | v.onPixelSizeChanged: {}                           | non-existent property |
      | point         | a member it does not have   | v.nope: 1                                          | non-existent property |
      | size          | a member it does not have   | v.nope: 1                                          | non-existent property |
      | rect          | a member it does not have   | v.nope: 1                                          | non-existent property |
      | color         | a member it does not have   | v.nope: 1                                          | non-existent property |
      | vector3d      | a member it does not have   | v.w: 1                                             | non-existent property |
      | quaternion    | a member it does not have   | v.nope: 1                                          | non-existent property |
      | geoCoordinate | a member it does not have   | v.nope: 1                                          | non-existent property |
      | geoCircle     | a member it does not have   | v.nope: 1                                          | non-existent property |
      | var           | a member                    | v.nope: 1                                          | non-existent property |
      | rect          | a member that is only read  | v.left: 1                                          | read-only property    |
      | color         | a member that is only read  | v.valid: true                                      | read-only property    |
      | geoCoordinate | a member that is only read  | v.isValid: true                                    | read-only property    |
      | geoCoordinate | an animation of such a one  | NumberAnimation on v.isValid { to: 1 }             | read-only property    |
      | font          | text for an int             | v.pixelSize: "x"                                   | int expected          |
      | font          | digits in text for an int   | v.pixelSize: "12"                                  | int expected          |
      | font          | a fraction for an int       | v.pixelSize: 1.5                                   | int expected          |
      | font          | text for a number           | v.pointSize: "x"                                   | number expected       |
      | font          | a number for a boolean      | v.bold: 1                                          | boolean expected      |
      | font          | a number for a text         | v.family: 3                                        | string expected       |
      | font          | a name its enum has not     | v.capitalization: "x"                              | unknown enumeration   |
      | point         | text for a number           | v.x: "x"                                           | number expected       |
      | size          | text for a number           | v.width: "x"                                       | number expected       |
      | rect          | a boolean for a number      | v.height: true                                     | number expected       |
      | color         | text for a number           | v.r: "x"                                           | number expected       |
      | vector3d      | text for a number           | v.z: "x"                                           | number expected       |
      | geoCoordinate | text for a number           | v.latitude: "x"                                    | number expected       |
      | geoRectangle  | text for a number           | v.height: "x"                                      | number expected       |
      | int           | a member                    | v.x: 1                                             | Invalid grouped property access |
      | string        | a member                    | v.length: 1                                        | Invalid grouped property access |

  Scenario Outline: A file that gives <what> through <way> does not load
    Given the file "Held.qml":
      """qml
      import QtQuick
      Item {
        property font label
        property alias toLabel: held.font
        property alias toSize: held.font.pixelSize
        Text { id: held }
      }
      """
    And the file "Bad.qml":
      """qml
      import QtQuick
      Item { <given> }
      """
    And the QML:
      """qml
      import QtQuick
      Loader { objectName: "loader"; source: "Bad.qml" }
      """
    Then the property "status" of "loader" is 3

    Examples:
      | what                      | way                  | given                                                                         |
      | a member there is not     | the object           | Held { label.nope: 1 }                                                        |
      | a member there is not     | an alias             | Held { toLabel.nope: 1 }                                                      |
      | a member there is not     | an id in a state     | Held { id: h } states: State { PropertyChanges { h.label.nope: 1 } }          |
      | a member there is not     | an id in a Binding   | Held { id: h } Binding { h.label.nope: 1 }                                    |
      | a member there is not     | a type's own value   | Text { font.nope: 1 }                                                         |
      | text for a number         | the object           | Held { label.pixelSize: "x" }                                                 |
      | text for a number         | an alias             | Held { toLabel.pixelSize: "x" }                                               |
      | text for a number         | an alias of a member | Held { toSize: "x" }                                                          |
      | text for a number         | an id in a state     | Held { id: h } states: State { PropertyChanges { h.label.pixelSize: "x" } }   |
      | text for a number         | an id in a Binding   | Held { id: h } Binding { h.label.pixelSize: "x" }                             |
      | text for a number         | a type's own value   | Text { font.pixelSize: "x" }                                                  |

  Scenario Outline: A member is given <what>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property string twelve: "12"
        property <type> v
        <given>
        property string seen: "" + v.<member>
      }
      """
    Then the property "seen" of "root" is "<seen>"
    And the log has no warnings

    Examples:
      | what                                | type  | given                              | member         | seen |
      | a number                            | font  | v.pixelSize: 12                    | pixelSize      | 12   |
      | a name of its enum                  | font  | v.capitalization: "AllUppercase"   | capitalization | 1    |
      | a value of its enum                 | font  | v.capitalization: Font.AllUppercase | capitalization | 1   |
      | a number where it takes any         | font  | v.pointSize: 9                     | pointSize      | 9    |
      | what a binding comes to, a text     | point | v.x: twelve                        | x              | 12   |
      | what a binding comes to, a text, for an int | font | v.pixelSize: twelve         | pixelSize      | 12   |
      | several at once                     | rect  | v { x: 3; width: 4 }               | right          | 7    |

  Scenario Outline: The hue, saturation and lightness of a colour are given one by one
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property color c: "<from>"
        Component.onCompleted: c.<member> = <value>
      }
      """
    Then the property "c" of "root" is "<shown>"

    Examples:
      | from      | member        | value | shown     |
      | red       | hsvHue        | 0.5   | #00ffff   |
      | red       | hsvSaturation | 0.5   | #ff7f7f   |
      | #80ff0000 | hsvValue      | 0.5   | #80800000 |
      | red       | hslHue        | 0.5   | #00ffff   |
      | red       | hslSaturation | 0.5   | #bf4040   |
      | red       | hslLightness  | 0.25  | #800000   |

  Scenario Outline: An object made of a text that gives a value <what> is refused
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string said
        Component.onCompleted: {
          try {
            Qt.createQmlObject('import QtQuick; Item { property <type> v; <given> }', root)
            said = "made"
          } catch (e) { said = e.qmlErrors[0].message.match(/<why>/)?.[0] ?? e.message }
        }
      }
      """
    Then the property "said" of "root" is "<why>"

    Examples:
      | what                      | type  | given            | why                   |
      | a member it does not have | font  | v.nope: 1        | non-existent property |
      | text for an int           | font  | v.pixelSize: "x" | int expected          |
      | text for a number         | point | v.x: "x"         | number expected       |
      | one that is only read     | rect  | v.left: 1        | read-only property    |
