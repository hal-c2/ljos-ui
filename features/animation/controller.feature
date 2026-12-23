# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-animationcontroller.html
#   https://doc.qt.io/qt-6/qml-qtquick-numberanimation.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: AnimationController
  An AnimationController moves an animation by hand: progress 0 is its start, 1 its end.

  Rule: Progress puts the animation at a moment, and completing runs it on from there

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int whole: 0
          property int ended: 0
          Rectangle { id: box; objectName: "box"; x: 5 }
          NumberAnimation {
            id: move; objectName: "move"
            target: box; property: "x"; from: 100; to: 200; duration: 1000
            onFinished: ended++
          }
          NumberAnimation {
            id: count; target: root; property: "whole"; from: 0; to: 10; duration: 1000
          }
          AnimationController { id: ctl; objectName: "ctl"; animation: move }
          function counting(p) { ctl.animation = count; ctl.progress = p }
        }
        """

    Scenario: The controller puts its animation at the start
      Then the property "x" of "box" is 100
      And the property "progress" of "ctl" is 0

    Scenario: The controlled animation is not running
      Then the property "running" of "move" is false

    Scenario Outline: Progress <progress> shows the value at that point
      When the property "progress" of "ctl" is set to <progress>
      Then the property "x" of "box" is <x>

      Examples:
        | progress | x   |
        | 0.25     | 125 |
        | 0.5      | 150 |
        | 1        | 200 |

    Scenario: Progress is kept between 0 and 1
      When the property "progress" of "ctl" is set to 1.5
      Then the property "progress" of "ctl" is 1
      And the property "x" of "box" is 200

    Scenario: Reaching the end by hand does not finish the animation
      When the property "progress" of "ctl" is set to 1
      Then the property "ended" of "root" is 0

    Scenario: A change to the animation is used after reload()
      When the property "to" of "move" is set to 300
      And the method "reload" of "ctl" is called
      And the property "progress" of "ctl" is set to 0.5
      Then the property "x" of "box" is 200

    Scenario Outline: A whole-number property takes the nearest whole number at <progress>
      When the method "counting" of "root" is called with <progress>
      Then the property "whole" of "root" is <value>

      Examples:
        | progress | value |
        | 0.24     | 2     |
        | 0.25     | 3     |
        | 0.34     | 3     |
        | 0.35     | 4     |
        | 0.96     | 10    |

    Scenario Outline: <method>() runs the animation on from where it is, at its own pace
      When the property "progress" of "ctl" is set to 0.5
      And the method "<method>" of "ctl" is called
      Then the property "x" of "box" is 150
      When 250 milliseconds pass
      Then the property "x" of "box" is within 10 of <on the way>
      When 1 second passes
      Then the property "progress" of "ctl" is <end>
      And the property "x" of "box" is <there>

      Examples:
        | method              | on the way | end | there |
        | completeToEnd       | 175        | 1   | 200   |
        | completeToBeginning | 125        | 0   | 100   |

    Scenario: An animation that runs on to its end neither runs nor finishes
      When the method "completeToEnd" of "ctl" is called
      And 200 milliseconds pass
      Then the property "running" of "move" is false
      When 1 second passes
      Then the property "x" of "box" is 200
      And the property "ended" of "root" is 0

    Scenario: Turned round on the way it goes back from where it is
      When the method "completeToEnd" of "ctl" is called
      And 500 milliseconds pass
      And the method "completeToBeginning" of "ctl" is called
      And 200 milliseconds pass
      Then the property "x" of "box" is within 10 of 130
      When 1 second passes
      Then the property "progress" of "ctl" is 0

    Scenario: Progress set on the way stops it there
      When the method "completeToEnd" of "ctl" is called
      And 200 milliseconds pass
      And the property "progress" of "ctl" is set to 0.75
      And 500 milliseconds pass
      Then the property "progress" of "ctl" is 0.75
      And the property "x" of "box" is 175

    Scenario: reload() stops it where it is
      When the method "completeToEnd" of "ctl" is called
      And 200 milliseconds pass
      And the method "reload" of "ctl" is called
      And 1 second passes
      Then the property "x" of "box" is within 10 of 120

    Scenario Outline: Progress is a part of one pass of an animation that has <loops>
      When the property "loops" of "move" is set to <loops>
      And the method "reload" of "ctl" is called
      And the property "progress" of "ctl" is set to 0.5
      Then the property "x" of "box" is 150
      When the method "completeToEnd" of "ctl" is called
      And 1 second passes
      Then the property "progress" of "ctl" is 1
      And the property "x" of "box" is 200

      Examples:
        | loops |
        | 3     |
        | -2    |

  Rule: What lies between two moments happens on the way

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property string ran: ""
          Rectangle { id: box; objectName: "box" }
          SequentialAnimation {
            id: steps
            ScriptAction { script: root.ran += "A" }
            PropertyAction { target: box; property: "y"; value: 7 }
            NumberAnimation { target: box; property: "x"; from: 0; to: 100; duration: 100 }
            ScriptAction { script: root.ran += "B" }
            NumberAnimation { target: box; property: "x"; from: 200; to: 300; duration: 100 }
            ScriptAction { script: root.ran += "C" }
          }
          AnimationController { objectName: "ctl"; animation: steps }
        }
        """

    Scenario: The scripts of a sequence run as progress passes them
      Then the property "ran" of "root" is "A"
      When the property "progress" of "ctl" is set to 0.75
      Then the property "ran" of "root" is "AB"
      And the property "x" of "box" is 250

    Scenario: Going back runs a script when its moment is left
      When the property "progress" of "ctl" is set to 0.75
      And the property "progress" of "ctl" is set to 0.5
      Then the property "ran" of "root" is "AB"
      When the property "progress" of "ctl" is set to 0.25
      Then the property "ran" of "root" is "ABB"

    Scenario: A PropertyAction sets its value once
      Then the property "y" of "box" is 7
      When the property "y" of "box" is set to 3
      And the property "progress" of "ctl" is set to 0.25
      Then the property "y" of "box" is 3

    Scenario: Run on to its end and back again each script runs once each way
      When the method "completeToEnd" of "ctl" is called
      And 500 milliseconds pass
      Then the property "ran" of "root" is "ABC"
      When the method "completeToBeginning" of "ctl" is called
      And 500 milliseconds pass
      Then the property "ran" of "root" is "ABCCBA"

    Scenario: reload() runs what lies before the present moment again
      When the property "progress" of "ctl" is set to 0.75
      And the method "reload" of "ctl" is called
      Then the property "ran" of "root" is "ABAB"

  Rule: Progress goes where a binding, a script or a run to an end last put it

    Scenario Outline: A group written in the controller is where a bound progress puts it at <pulled>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: pull; objectName: "pull"
          property real pulled: 0
          Rectangle { id: knob; objectName: "knob"; width: 10; height: 10 }
          AnimationController {
            progress: pull.pulled
            animation: ParallelAnimation {
              NumberAnimation { target: knob; property: "x"; from: 0; to: 80; duration: 200; easing.type: Easing.OutQuad }
              SequentialAnimation {
                PauseAnimation { duration: 100 }
                NumberAnimation { target: knob; property: "opacity"; from: 1; to: 0; duration: 100 }
              }
            }
          }
        }
        """
      When the property "pulled" of "pull" is set to <pulled>
      Then the property "x" of "knob" is <x>
      And the property "opacity" of "knob" is <opacity>

      Examples:
        | pulled | x  | opacity |
        | 0.25   | 35 | 1       |
        | 0.5    | 60 | 1       |
        | 0.75   | 75 | 0.5     |
        | 1      | 80 | 0       |

    Scenario: A bound progress is still bound after the animation ran on to its end
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: pull; objectName: "pull"
          property real pulled: 0.25
          AnimationController {
            objectName: "ctl"; progress: pull.pulled
            animation: NumberAnimation { target: pull; property: "x"; from: 0; to: 100; duration: 200 }
          }
        }
        """
      When the method "completeToEnd" of "ctl" is called
      And 500 milliseconds pass
      Then the property "x" of "pull" is 100
      When the property "pulled" of "pull" is set to 0.5
      Then the property "x" of "pull" is 50

    Scenario Outline: <method>() without an animation does nothing
      Given the QML:
        """qml
        import QtQuick
        Item { AnimationController { objectName: "ctl"; progress: 0.5 } }
        """
      When the method "<method>" of "ctl" is called
      And 100 milliseconds pass
      Then the property "progress" of "ctl" is 0.5
      And the log has no warnings

      Examples:
        | method              |
        | completeToEnd       |
        | completeToBeginning |

    Scenario: A script that moves the controller it runs under is followed each time
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int turns: 0
          AnimationController {
            id: ctl; objectName: "ctl"
            animation: SequentialAnimation {
              PauseAnimation { duration: 100 }
              ScriptAction { script: if (++root.turns < 40) ctl.progress = ctl.progress < 0.5 ? 1 : 0 }
              PauseAnimation { duration: 100 }
            }
          }
        }
        """
      When the property "progress" of "ctl" is set to 1
      Then the property "turns" of "root" is 40
      And the property "progress" of "ctl" is 0

    Scenario Outline: A script that puts the controller it runs under at <put> and calls <method>() has it run on from there
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int turns: 0
          AnimationController {
            id: ctl; objectName: "ctl"
            animation: SequentialAnimation {
              PauseAnimation { duration: 100 }
              ScriptAction { script: if (++root.turns < 2) { ctl.progress = <put>; ctl.<method>() } }
              PauseAnimation { duration: 100 }
            }
          }
        }
        """
      When the property "progress" of "ctl" is set to 0.7
      And 1000 milliseconds pass
      Then the property "progress" of "ctl" is <end>

      Examples:
        | put | method              | end |
        | 0.2 | completeToEnd       | 1   |
        | 0.8 | completeToBeginning | 0   |

    Scenario Outline: An animation that takes no time shows its end also when gone back over by <way>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real level: -1
          AnimationController {
            id: ctl; objectName: "ctl"
            animation: SequentialAnimation {
              PauseAnimation { duration: 100 }
              NumberAnimation { target: root; property: "level"; from: 0; to: 100; duration: 0 }
              PauseAnimation { duration: 100 }
            }
          }
          function byHand() { ctl.progress = 0.25 }
          function running() { ctl.completeToBeginning() }
        }
        """
      When the property "progress" of "ctl" is set to 0.75
      And the property "level" of "root" is set to 7
      And the method "<call>" of "root" is called
      And 500 milliseconds pass
      Then the property "level" of "root" is 100

      Examples:
        | way        | call    |
        | hand       | byHand  |
        | running on | running |
