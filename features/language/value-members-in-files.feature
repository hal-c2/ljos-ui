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
      | geoCircle     | a member of a value in it   | v.center.latitude: 1                               | Property assignment expected |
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

  # hal-c2/ljos-ui#2167. A button's `icon` is a value, and so is its colour.
  Scenario Outline: A file that gives a member to a value inside <what> does not load
    Given the file "Iconed.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        property alias toIcon: held.icon
        Button { id: held }
      }
      """
    And the file "Bad.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item { <given> }
      """
    And the QML:
      """qml
      import QtQuick
      Loader { objectName: "loader"; source: "Bad.qml" }
      """
    Then the property "status" of "loader" is 3
    And the log has a warning matching "Bad\.qml:3:.*Property assignment expected"

    Examples:
      | what                    | given                                                                    |
      | an icon                 | Button { icon.color.b: 1 }                                               |
      | an icon given whole     | Button { icon.color: "red"; icon.color.b: 1 }                            |
      | an icon, a binding      | Button { icon.color.b: width }                                           |
      | an icon's group         | Button { icon { color.b: 1 } }                                           |
      | an icon, as a group     | Button { icon.color { b: 1 } }                                           |
      | an action's icon        | Action { icon.color.b: 1 }                                               |
      | an alias of an icon     | Iconed { toIcon.color.b: 1 }                                             |
      | an icon, in a Binding   | Button { id: b } Binding { b.icon.color.b: 1 }                           |
      | an icon, in a state     | Button { id: b } states: State { PropertyChanges { b.icon.color.b: 1 } } |
      | a handler's point       | TapHandler { point.position.x: 1 }                                       |

  # Qt 6.11.2 and 6.12.1 crash on these two.
  @qt-diverges
  Scenario Outline: A file that puts <what> on a member of a value inside a value does not load
    Given the file "Bad.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Button { <given> }
      """
    And the QML:
      """qml
      import QtQuick
      Loader { objectName: "loader"; source: "Bad.qml" }
      """
    Then the property "status" of "loader" is 3
    And the log has a warning matching "Bad\.qml:3:.*Property assignment expected"

    Examples:
      | what         | given                                              |
      | an animation | NumberAnimation on icon.color.b { to: 1 }          |
      | a Behavior   | Behavior on icon.color.b { NumberAnimation { } }   |

  Scenario: A value an object or an alias holds is given its members
    Given the file "Iconed.qml":
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        property alias toColor: held.icon.color
        Button { id: held; icon.color: "#102030" }
      }
      """
    And the QML:
      """qml
      import QtQuick
      Item {
        Rectangle { objectName: "edged"; border.color.b: 1 }
        Iconed { objectName: "iconed"; toColor.b: 1 }
      }
      """
    Then the property "border.color" of "edged" is "#0000ff"
    And the property "toColor" of "iconed" is "#1020ff"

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

  Scenario Outline: A file gives a colour one of them: <from>, <member>: <value>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        component Card: Item {
          property color c: "<from>"
          property alias tint: inner.c
          Item { id: inner; property color c: "<from>" }
        }
        property real given: <value>
        Card { objectName: "dotted"; c.<member>: <value>; tint.<member>: <value> }
        Card { objectName: "grouped"; c { <member>: <value> } }
        Card { objectName: "bound"; c.<member>: root.given; tint.<member>: root.given }
      }
      """
    Then the property "c" of "dotted" is "<shown>"
    And the property "tint" of "dotted" is "<shown>"
    And the property "c" of "grouped" is "<shown>"
    And the property "c" of "bound" is "<shown>"
    And the property "tint" of "bound" is "<shown>"

    Examples:
      | from      | member        | value | shown     |
      | red       | hsvHue        | 0.5   | #00ffff   |
      | red       | hsvSaturation | 0.5   | #ff7f7f   |
      | #80ff0000 | hsvValue      | 0.5   | #80800000 |
      | red       | hslHue        | 0.5   | #00ffff   |
      | red       | hslSaturation | 0.5   | #bf4040   |
      | red       | hslLightness  | 0.25  | #800000   |
      | #336699   | hsvHue        | 0.1   | #997033   |
      | #336699   | hsvSaturation | 0.25  | #738699   |
      | #80336699 | hsvValue      | 0.9   | #804d99e6 |
      | #336699   | hslHue        | 0.1   | #997033   |
      | #336699   | hslSaturation | 0.9   | #0a66c2   |
      | #80336699 | hslLightness  | 0.7   | #808cb3d9 |

  Scenario Outline: A state or an animation gives a colour its <member>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        component Card: Item { property color c: "#336699" }
        Card { id: stated; objectName: "stated" }
        Card {
          objectName: "moved"
          NumberAnimation on c.<member> { to: <value>; duration: 1 }
        }
        states: State {
          name: "given"
          PropertyChanges { stated.c.<member>: <value> }
        }
        Component.onCompleted: state = "given"
      }
      """
    Then the property "c" of "stated" is "<shown>"
    And the property "c" of "moved" becomes "<shown>" within 5000 milliseconds

    Examples:
      | member        | value | shown   |
      | hsvHue        | 0.1   | #997033 |
      | hsvSaturation | 0.25  | #738699 |
      | hslHue        | 0.1   | #997033 |
      | hslSaturation | 0.9   | #0a66c2 |

  Scenario Outline: A colour given <given> is <shown>
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string seen
        component Card: Item { property color c<from> }
        Card { id: card; c { <given> } }
        Component.onCompleted: seen = "" + card.c
      }
      """
    Then the property "seen" of "root" is "<shown>"

    Examples: A grey has no hue, and takes none by its saturation
      | from      | given                                       | shown     |
      | : "gray"  | hsvHue: 0.5                                 | #808080   |
      | : "gray"  | hsvSaturation: 0.5                          | #808080   |
      | : "gray"  | hslSaturation: 0.5                          | #808080   |
      | : "black" | hsvValue: 0.5                               | #808080   |

    Examples: Members given together keep the hue, also where there is no colour yet
      | from      | given                                       | shown     |
      |           | hsvHue: 0.5; hsvSaturation: 1; hsvValue: 1  | #00ffff   |
      |           | hsvValue: 1; hsvSaturation: 1; hsvHue: 0.5  | #00ffff   |
      |           | hslHue: 0.5; hslSaturation: 1; hslLightness: 0.5 | #00ffff |
      |           | hsvSaturation: 1; hsvValue: 1               | #ff0000   |
      | : "gray"  | hsvHue: 0.5; hsvSaturation: 1               | #008080   |

    Examples: -1 is a grey's hue, and any other number out of range leaves no colour
      | from      | given                                       | shown     |
      | : "red"   | hsvHue: -1                                  | #ffffff   |
      | : "red"   | hslHue: -1                                  | #808080   |
      | : "red"   | hsvHue: 1.5                                 | #000000   |
      | : "red"   | hsvSaturation: -0.5                         | #000000   |

  Scenario Outline: A script that gives a colour <member>: <value> gives <shown>
    Given the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        property color c: "<from>"
        property bool valid
        Component.onCompleted: { c.<member> = <value>; valid = c.valid }
      }
      """
    Then the property "c" of "root" is "<shown>"
    And the property "valid" of "root" is <valid>

    Examples:
      | from      | member        | value     | shown     | valid |
      | gray      | hsvSaturation | 0.5       | #808080   | true  |
      | gray      | hslSaturation | 0.5       | #808080   | true  |
      | #80336699 | hsvHue        | -1        | #80999999 | true  |
      | #80336699 | hslHue        | -1        | #80666666 | true  |
      | #80336699 | hsvHue        | -0.25     | #000000   | false |
      | #80336699 | hsvValue      | 1.5       | #000000   | false |
      | #80336699 | hslLightness  | 2         | #000000   | false |
      | #80336699 | hsvHue        | undefined | #000000   | false |

  Scenario: An alias of a colour's hue, saturation or lightness reads it
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property color c: "#336699"
        property alias hue: root.c.hsvHue
        property alias saturation: root.c.hsvSaturation
        property alias light: root.c.hslLightness
        property string seen
        Component.onCompleted:
          seen = [hue, saturation, light].map((n) => n.toFixed(4)).join(" ")
      }
      """
    Then the property "seen" of "root" is "0.5833 0.6667 0.4000"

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
