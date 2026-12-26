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
