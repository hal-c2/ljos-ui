# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-propertychanges.html
#   https://doc.qt.io/qt-6/qml-font.html
#   https://doc.qt.io/qt-6/qml-qtpositioning-geocoordinate.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A state changes one member of a value and leaves the others alone
  A state that changes `label.font.italic` takes over the italic and nothing else: the other
  members go on following what they are bound to, a script's writes to them are theirs, and
  what they were given while the state was on stays when it is left.

  Rule: A font whose pixel size and bold are bound, and whose italic a state changes

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          property bool flag: true
          property bool slanted: true
          readonly property string is: label.font.pixelSize + " " + label.font.bold + " " + label.font.italic
          Text { id: label; font.pixelSize: root.size; font.bold: root.flag }
          function give() { label.font.pixelSize = 30 }
          function bind() { label.font.pixelSize = Qt.binding(() => root.size + 8) }
          function upright() { label.font.italic = false }
          states: [
            State { name: "on"; PropertyChanges { label.font.italic: true } },
            State { name: "follows"; PropertyChanges { label.font.italic: root.slanted } },
            State { name: "more"; extend: "on"; PropertyChanges { label.font.pixelSize: 33 } }
          ]
        }
        """

    Scenario: The other members go on following while the state is on
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "12 true true"
      When the property "flag" of "root" is set to false
      Then the property "is" of "root" is "12 false true"
      When the property "size" of "root" is set to 21
      Then the property "is" of "root" is "21 false true"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "21 false false"

    Scenario: What a script gives another member while the state is on stays
      When the property "state" of "root" is set to "on"
      And the method "give" of "root" is called
      Then the property "is" of "root" is "30 true true"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "30 true false"
      When the property "flag" of "root" is set to false
      Then the property "is" of "root" is "30 false false"

    Scenario: What a script binds another member to while the state is on stays bound
      When the property "state" of "root" is set to "on"
      And the method "bind" of "root" is called
      Then the property "is" of "root" is "20 true true"
      When the property "state" of "root" is set to ""
      And the property "size" of "root" is set to 13
      Then the property "is" of "root" is "21 true false"

    Scenario: What a script gives the state's own member goes with the state
      When the property "state" of "root" is set to "on"
      And the method "upright" of "root" is called
      Then the property "is" of "root" is "12 true false"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "12 true false"

    Scenario: The state's member follows what the state binds it to
      When the property "state" of "root" is set to "follows"
      And the property "slanted" of "root" is set to false
      And the property "size" of "root" is set to 15
      Then the property "is" of "root" is "15 true false"
      When the property "state" of "root" is set to ""
      And the property "size" of "root" is set to 16
      Then the property "is" of "root" is "16 true false"

    Scenario: A state that extends another changes a second member
      When the property "state" of "root" is set to "on"
      And the property "state" of "root" is set to "more"
      Then the property "is" of "root" is "33 true true"
      When the property "flag" of "root" is set to false
      Then the property "is" of "root" is "33 false true"
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "12 false true"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "12 false false"

  Rule: Whatever holds the value and however the state reaches it

    Scenario: What an alias of a third member is bound to or given leaves the state's bindings alone
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 24
          property bool slanted: true
          property real gap: 3
          property alias spacing: label.font.letterSpacing
          readonly property string is: label.font.pixelSize + " " + label.font.italic + " " + label.font.letterSpacing
          Text { id: label; font.pixelSize: 10 }
          function bind() { spacing = Qt.binding(() => root.gap) }
          function give() { spacing = 7 }
          states: State {
            name: "on"
            PropertyChanges { label.font.pixelSize: root.size; label.font.italic: root.slanted }
          }
        }
        """
      When the property "state" of "root" is set to "on"
      And the method "bind" of "root" is called
      Then the property "is" of "root" is "24 true 3"
      When the property "size" of "root" is set to 30
      And the property "slanted" of "root" is set to false
      And the property "gap" of "root" is set to 4
      Then the property "is" of "root" is "30 false 4"
      When the method "give" of "root" is called
      And the property "size" of "root" is set to 32
      And the property "slanted" of "root" is set to true
      And the property "gap" of "root" is set to 5
      Then the property "is" of "root" is "32 true 7"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "10 false 7"

    Scenario: A state gives some members and binds another
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 24
          readonly property string is: label.font.pixelSize + " " + label.font.italic + " " +
            label.font.bold + " " + label.font.letterSpacing
          Text { id: label; font.pixelSize: 10 }
          states: State {
            name: "on"
            PropertyChanges {
              label.font.italic: true
              label.font.bold: true
              label.font.pixelSize: root.size
              label.font.letterSpacing: root.size / 8
            }
          }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "24 true true 3"
      When the property "size" of "root" is set to 32
      Then the property "is" of "root" is "32 true true 4"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "10 false false 0"
      When the property "size" of "root" is set to 40
      Then the property "is" of "root" is "10 false false 0"

    Scenario: A member of a coordinate is changed, and the others are left alone
      Given the file "Place.qml":
        """qml
        import QtQuick
        import QtPositioning
        Item { property geoCoordinate at: QtPositioning.coordinate(1, 2) }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property real north: 10
          property real east: 20
          readonly property string is: place.at.latitude + " " + place.at.longitude + " " + place.at.altitude
          Place { id: place; at.latitude: root.north; at.longitude: 5 }
          function give() { place.at.longitude = 30 }
          function bind() { place.at.longitude = Qt.binding(() => root.east) }
          states: State { name: "on"; PropertyChanges { place.at.altitude: 100 } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "10 5 100"
      When the property "north" of "root" is set to 11
      Then the property "is" of "root" is "11 5 100"
      When the method "give" of "root" is called
      Then the property "is" of "root" is "11 30 100"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "11 30 NaN"
      When the property "state" of "root" is set to "on"
      And the method "bind" of "root" is called
      And the property "state" of "root" is set to ""
      And the property "east" of "root" is set to 21
      Then the property "is" of "root" is "11 21 NaN"

    Scenario Outline: The member's own <own> comes back after a script writes the whole value
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property bool slanted: true
          readonly property string is: label.font.pixelSize + " " + label.font.bold + " " + label.font.italic
          Text { id: label; font.pixelSize: 12; font.italic: <gives> }
          function whole() { label.font = Qt.font({ pixelSize: 50, bold: true }) }
          states: State { name: "on"; PropertyChanges { label.font.italic: false } }
        }
        """
      When the property "state" of "root" is set to "on"
      And the method "whole" of "root" is called
      Then the property "is" of "root" is "50 true false"
      When the property "state" of "root" is set to ""
      Then the property "is" of "root" is "50 true true"
      When the property "slanted" of "root" is set to false
      Then the property "is" of "root" is "50 true <then>"

      Examples:
        | own     | gives        | then  |
        | value   | true         | true  |
        | binding | root.slanted | false |

    Scenario: A state that gives nothing back leaves its binding in place
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          property bool flag: true
          readonly property string is: label.font.pixelSize + " " + label.font.bold
          Text { id: label; font.pixelSize: root.size; font.bold: root.flag }
          states: State {
            name: "on"
            PropertyChanges { restoreEntryValues: false; label.font.pixelSize: root.size + 5 }
          }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "17 true"
      When the property "state" of "root" is set to ""
      And the property "size" of "root" is set to 20
      Then the property "is" of "root" is "25 true"
      When the property "flag" of "root" is set to false
      Then the property "is" of "root" is "25 false"

    Scenario: A font bound whole comes back when the state is left
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          readonly property string is: label.font.pixelSize + " " + label.font.italic
          Text { id: other; objectName: "other"; font.pixelSize: 15 }
          Text { id: label; font: other.font }
          states: State { name: "on"; PropertyChanges { label.font.italic: true } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "15 true"
      When the property "state" of "root" is set to ""
      And the property "font.pixelSize" of "other" is set to 16
      Then the property "is" of "root" is "16 false"

    Scenario Outline: A state changes a member through <what>, and the others go on following
      Given the file "Tag.qml":
        """qml
        import QtQuick
        Item {
          property alias face: words.font
          property alias slanted: words.font.italic
          Text { id: words }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 12
          property bool lean: true
          readonly property string is: tag.face.pixelSize + " " + tag.face.italic
          Tag { id: tag; face.pixelSize: root.size }
          states: State { name: "on"; PropertyChanges { tag.<member>: root.lean } }
        }
        """
      When the property "state" of "root" is set to "on"
      Then the property "is" of "root" is "12 true"
      When the property "size" of "root" is set to 21
      Then the property "is" of "root" is "21 true"
      When the property "lean" of "root" is set to false
      Then the property "is" of "root" is "21 false"
      When the property "lean" of "root" is set to true
      And the property "state" of "root" is set to ""
      And the property "size" of "root" is set to 22
      Then the property "is" of "root" is "22 false"

      Examples:
        | what                   | member      |
        | an alias of the font   | face.italic |
        | an alias of the member | slanted     |

  # https://github.com/hal-c2/ljos-ui/issues/2051
  Rule: What gives the whole font is what it was before the state, and is again once the state is left

    Scenario Outline: The whole font is bound, and <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root
          objectName: "root"
          property int size: 10
          property string is
          Text { id: other; font.pixelSize: 20 }
          Text { id: label; font: other.font }
          states: State { name: "on"; PropertyChanges { label.font.pixelSize: root.size } }
          function look() { is += (is ? " " : "") + label.font.pixelSize + (label.font.bold ? "b" : "") }
          function enter() { state = "on"; look() }
          function leave() { state = ""; look() }
          function grow() { size += 1; look() }
          function growOther() { other.font.pixelSize += 1; look() }
          function embolden() { label.font.bold = true; look() }
          function emboldenHeld() { const f = label.font; f.bold = true; look() }
          function give() { label.font.pixelSize = 77; look() }
          function bindAgain() { label.font = Qt.binding(() => other.font); look() }
          function run() { look(); <does> }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<is>"

      Examples:
        | what                                                  | does                                                              | is                            |
        | the state is entered and left                         | enter(); grow(); leave(); growOther()                             | 20 10 11 20 21                |
        | a script writes another member                        | enter(); grow(); embolden(); grow(); growOther(); leave(); growOther() | 20 10 11 11b 12b 12b 21 22 |
        | a script writes another member through a variable     | enter(); grow(); emboldenHeld(); grow()                           | 20 10 11 11b 12b              |
        | a script writes another member before the state       | embolden(); enter(); grow(); leave(); growOther()                 | 20 20b 10b 11b 20b 20b        |
        | a script writes the state's member                    | enter(); give(); grow(); leave(); growOther()                     | 20 10 77 77 20 21             |
        | a script binds the whole again                        | enter(); bindAgain(); grow(); leave(); growOther()                | 20 10 20 20 20 21             |

    Scenario Outline: A Binding holds the whole font, and <what>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int size: 10
          property bool held: false
          property string is
          Text { id: other; font.pixelSize: 20 }
          Text { id: label; font.pixelSize: 15 }
          Binding { target: label; property: "font"; value: other.font; when: root.held }
          states: [
            State { name: "on"; PropertyChanges { label.font.pixelSize: root.size } },
            State { name: "ten"; PropertyChanges { label.font.pixelSize: 10 } }
          ]
          function look() { is += (is ? " " : "") + label.font.pixelSize + (label.font.bold ? "b" : "") }
          function hold() { held = true; look() }
          function free() { held = false; look() }
          function enter() { state = "on"; look() }
          function enterTen() { state = "ten"; look() }
          function leave() { state = ""; look() }
          function grow() { size += 1; look() }
          function growOther() { other.font.pixelSize += 1; look() }
          function embolden() { label.font.bold = true; look() }
          function give() { label.font.pixelSize = 77; look() }
          function run() { look(); <does> }
        }
        """
      When the method "run" of "root" is called
      Then the property "is" of "root" is "<is>"

      Examples:
        | what                                               | does                                                                 | is                           |
        | the state is left first                            | hold(); enter(); grow(); leave(); free()                             | 15 20 10 11 20 15            |
        | the Binding lets go first                          | hold(); enter(); grow(); free(); grow(); leave()                     | 15 20 10 11 11 12 20         |
        | a script writes another member                     | hold(); enter(); grow(); embolden(); grow(); leave(); free()         | 15 20 10 11 11b 12b 20b 20b  |
        | a script writes another member before the state    | hold(); embolden(); enter(); grow(); leave(); free()                 | 15 20 20b 10b 11b 20b 20b    |
        | a script writes the state's member                 | hold(); enter(); give(); grow(); leave(); free()                     | 15 20 10 77 77 20 15         |
        | its value changes, and it lets go first            | hold(); enter(); growOther(); free(); grow(); leave()                | 15 20 10 21 15 15 20         |
        | its value changes over a size the state only gives | hold(); enterTen(); growOther(); leave(); free()                     | 15 20 10 21 20 20            |
        | the state only gives a size                        | hold(); enterTen(); embolden(); leave(); free()                      | 15 20 10 10b 20b 20b         |
