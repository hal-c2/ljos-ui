# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-transition.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertyanimation.html
#   https://doc.qt.io/qt-6/qml-qtquick-propertyaction.html
# https://github.com/hal-c2/ljos-ui/issues/2166
# Verified on Qt 6.11.2 and 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A transition animates members of values
  An animation of a transition that names a member (`font.pixelSize`, `p.x`) takes it from
  where it was to what the state gives it. The members a state gives that no animation names
  are new at once, and those no state gives stay as they are.

  Background:
    Given the file "Shown.qml":
      """qml
      import QtQuick
      Item {
        id: shown
        property point p: Qt.point(0, 0)
        property real n: 100
        property alias font: t.font
        property real size: t.font.pixelSize
        property bool bold: t.font.bold
        property real spacing: t.font.letterSpacing
        property real px: p.x
        property real py: p.y
        function other() { p.y = 7 }
        Text { id: t; font.pixelSize: 10 }
      }
      """

  Scenario: The members it names go there and back, the others are new at once
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State {
          name: "on"
          PropertyChanges { r.font.pixelSize: 110; r.font.bold: true; r.p.x: 100; r.p.y: 100 }
        }
        transitions: Transition {
          NumberAnimation { target: r; properties: "font.pixelSize,p.x"; duration: 2000 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "size" of "root" is at least 30
    And the property "size" of "root" is at most 90
    And the property "px" of "root" is at least 20
    And the property "px" of "root" is at most 80
    And the property "bold" of "root" is true
    And the property "py" of "root" is 100
    When 2 seconds pass
    Then the property "size" of "root" is 110
    And the property "px" of "root" is 100
    When the property "state" of "root" is set to ""
    And 1 second passes
    Then the property "size" of "root" is at least 30
    And the property "size" of "root" is at most 90
    And the property "px" of "root" is at least 20
    And the property "px" of "root" is at most 80
    And the property "bold" of "root" is false
    And the property "py" of "root" is 0
    When 2 seconds pass
    Then the property "size" of "root" is 10
    And the property "px" of "root" is 0

  Scenario: One after the other
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p.x: 100; r.p.y: 100 } }
        transitions: Transition {
          SequentialAnimation {
            NumberAnimation { target: r; property: "p.x"; duration: 1000 }
            NumberAnimation { target: r; property: "p.y"; duration: 2000 }
          }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 2 seconds pass
    Then the property "px" of "root" is 100
    And the property "py" of "root" is at least 20
    And the property "py" of "root" is at most 80
    When 2 seconds pass
    Then the property "py" of "root" is 100

  Scenario: Another member written on the way stays written
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p.x: 100 } }
        transitions: Transition { NumberAnimation { target: r; property: "p.x"; duration: 2000 } }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    And the method "other" of "root" is called
    And 2 seconds pass
    Then the property "px" of "root" is 100
    And the property "py" of "root" is 7

  Scenario: A member the state binds follows its binding once it is there
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p.x: r.n; r.p.y: r.n } }
        transitions: Transition { NumberAnimation { target: r; property: "p.x"; duration: 2000 } }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "px" of "root" is at least 20
    And the property "px" of "root" is at most 80
    When 2 seconds pass
    Then the property "px" of "root" is 100
    And the property "py" of "root" is 100
    When the property "n" of "root" is set to 40
    Then the property "px" of "root" is 40
    And the property "py" of "root" is 40

  Scenario: The way of its own an animation has ends at the state's value
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p.x: 40 } }
        transitions: Transition {
          to: "on"
          NumberAnimation { target: r; property: "p.x"; from: 100; to: 200; duration: 2000 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "px" of "root" is at least 100
    When 2 seconds pass
    Then the property "px" of "root" is 40

  Scenario: A member no state gives is taken where the animation says, and stays
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.font.pixelSize: 110 } }
        transitions: Transition {
          to: "on"
          NumberAnimation { target: r; property: "font.letterSpacing"; to: 9; duration: 500 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "size" of "root" is 110
    And the property "spacing" of "root" is 9
    When the property "state" of "root" is set to ""
    And 1 second passes
    Then the property "size" of "root" is 10
    And the property "spacing" of "root" is 9

  # A change of the whole value is not one of its members: the animation
  # that names one has no end to go to, and one of its own is no state's.
  Scenario Outline: A state gives the whole value, the animation names a member with <to>
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p: "100,200" } }
        transitions: Transition {
          NumberAnimation { target: r; property: "p.x"; <end>; duration: 500 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "px" of "root" is <px>
    And the property "py" of "root" is 200

    Examples:
      | to         | end        | px  |
      | no end     | from: 0    | 100 |
      | its own to | to: 50     | 50  |

  Scenario Outline: The whole value's name finds no change of <member>
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.<member>: 100 } }
        transitions: Transition {
          PropertyAnimation { target: r; properties: "p,font"; duration: 2000 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "<shown>" of "root" is 100

    Examples:
      | member         | shown |
      | p.x            | px    |
      | font.pixelSize | size  |

  Scenario: A Behavior takes a member no animation of the transition names
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        Behavior on p.x { NumberAnimation { duration: 2000 } }
        states: State { name: "on"; PropertyChanges { r.p.x: 100; r.p.y: 100 } }
        transitions: Transition { NumberAnimation { target: r; property: "p.y"; duration: 2000 } }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "px" of "root" is at least 20
    And the property "px" of "root" is at most 80
    And the property "py" of "root" is at least 20
    And the property "py" of "root" is at most 80
    When 2 seconds pass
    Then the property "px" of "root" is 100
    And the property "py" of "root" is 100

  Scenario: The next change of state goes on from where the member is
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.p.x: 100 } }
        transitions: Transition { NumberAnimation { target: r; property: "p.x"; duration: 2000 } }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    And the property "state" of "root" is set to ""
    And 100 milliseconds pass
    Then the property "px" of "root" is at least 20
    When 3 seconds pass
    Then the property "px" of "root" is 0

  Scenario: A PropertyAction gives a member the state's value at its turn
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.font.bold: true; r.font.pixelSize: 110 } }
        transitions: Transition {
          to: "on"
          SequentialAnimation {
            PauseAnimation { duration: 1000 }
            PropertyAction { target: r; property: "font.bold" }
            PauseAnimation { duration: 1000 }
          }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 500 milliseconds pass
    Then the property "bold" of "root" is false
    And the property "size" of "root" is 110
    When 1 second passes
    Then the property "bold" of "root" is true

  Scenario Outline: The value of its own a PropertyAction gives <name> lasts as long as the transition
    Given the QML:
      """qml
      import QtQuick
      Shown {
        id: r; objectName: "root"
        states: State { name: "on"; PropertyChanges { r.<name>: 100 } }
        transitions: Transition {
          to: "on"
          PropertyAction { target: r; property: "<name>"; value: 77 }
          PauseAnimation { duration: 1000 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 500 milliseconds pass
    Then the property "<shown>" of "root" is 77
    When 1 second passes
    Then the property "<shown>" of "root" is 100

    Examples:
      | name    | shown   |
      | p.x     | px      |
      | z       | z       |

  # Qt 6.11 finds a change of `border.color.r` by the name after the group,
  # `color.r`, only. In Ljós a property has one name wherever a file writes
  # it, and that one is what an animation finds it by.
  @qt-diverges
  Scenario: A member of a group's colour is found by its whole name
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: r; objectName: "root"
        property real red: border.color.r
        border.color: "#000000"
        states: State { name: "on"; PropertyChanges { r.border.color.r: 1 } }
        transitions: Transition {
          NumberAnimation { target: r; property: "border.color.r"; duration: 2000 }
        }
      }
      """
    When the property "state" of "root" is set to "on"
    And 1 second passes
    Then the property "red" of "root" is at least 0.2
    And the property "red" of "root" is at most 0.8
    When 2 seconds pass
    Then the property "red" of "root" is 1
