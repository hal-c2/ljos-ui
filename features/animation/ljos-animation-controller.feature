# Sources:
#   docs/DIALECT.md §4.9 and §4.14 (the animations are Ljos.Ui's as they are)
#   https://github.com/hal-c2/ljos-ui/issues/1688
#   https://github.com/hal-c2/ljos-ui/issues/1727
#   https://doc.qt.io/qt-6/qml-qtquick-animationcontroller.html
# `Ljos.Ui` is Ljós's own module, so nothing here runs on Qt. What each of these files does as it is
# written, on Qt too, is features/animation/controller.feature. A file the pass kept would still have
# a Rectangle's `color`: its `fill` is what says that the file was lowered.

@ljos-only
Feature: AnimationController in Ljós's API
  An AnimationController puts an animation at a point of its run by hand:
  a finger that pulls a drawer open, a page that scrolls its header away.
  Ljós's API has Qt's as it is, so a file lowered to it moves the same.

  Rule: A lowered controller moves its animation as Qt's does

    Background:
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property int ended: 0
          Rectangle { id: box; objectName: "box"; x: 5; width: 50; height: 50; color: "#204060" }
          NumberAnimation {
            id: move; objectName: "move"
            target: box; property: "x"; from: 100; to: 200; duration: 1000
            onFinished: root.ended++
          }
          AnimationController { objectName: "ctl"; animation: move }
        }
        """

    Scenario: Lowered, the controller puts its animation at the start and does not run it
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is 100
      And the property "running" of "move" is false

    Scenario Outline: Lowered, progress <progress> shows the value at that point
      When the property "progress" of "ctl" is set to <progress>
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is <x>
      And the property "progress" of "ctl" is <kept>
      And the property "ended" of "root" is 0

      Examples:
        | progress | x   | kept |
        | 0.25     | 125 | 0.25 |
        | 0.5      | 150 | 0.5  |
        | 1        | 200 | 1    |
        | 1.5      | 200 | 1    |

    Scenario: Lowered, a change to the animation is used after reload()
      When the property "to" of "move" is set to 300
      And the method "reload" of "ctl" is called
      And the property "progress" of "ctl" is set to 0.5
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is 200

    Scenario Outline: Lowered, <method>() runs the animation on from where it is
      When the property "progress" of "ctl" is set to 0.5
      And the method "<method>" of "ctl" is called
      And 250 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is within 10 of <on the way>
      When 1 second passes
      Then the property "x" of "box" is <there>
      And the property "progress" of "ctl" is <end>
      And the property "ended" of "root" is 0

      Examples:
        | method              | on the way | there | end |
        | completeToEnd       | 175        | 200   | 1   |
        | completeToBeginning | 125        | 100   | 0   |

  Rule: A lowered controller follows what its progress is bound to

    Scenario Outline: Lowered, a group written in the controller is where the bound value puts it at <pulled>
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: pull; objectName: "pull"; width: 100; height: 40; color: "#204060"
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
      Then the property "fill" of "pull" is "#204060"
      And the property "x" of "knob" is <x>
      And the property "opacity" of "knob" is <opacity>

      Examples:
        | pulled | x  | opacity |
        | 0.25   | 35 | 1       |
        | 0.5    | 60 | 1       |
        | 0.75   | 75 | 0.5     |
        | 1      | 80 | 0       |

  Rule: A file written in Ljós's API has the controller

    Scenario: A file of Ljos.Ui moves an animation by hand
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          id: box; width: 50; height: 50; fill: "#204060"
          objectName: "box"
          AnimationController {
            objectName: "ctl"
            animation: NumberAnimation { target: box; property: "x"; from: 100; to: 200; duration: 1000 }
          }
        }
        """
      When the property "progress" of "ctl" is set to 0.5
      Then the property "x" of "box" is 150
      And the log has no warnings

    Scenario: A finger that lets go of a drawer lets it run on open
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          id: drawer; objectName: "drawer"; width: 50; height: 50
          function letGo(): void {
            if (hand.progress > 0.3) hand.completeToEnd()
            else hand.completeToBeginning()
          }
          AnimationController {
            id: hand; objectName: "hand"
            animation: NumberAnimation { target: drawer; property: "x"; from: -50; to: 0; duration: 200 }
          }
        }
        """
      When the property "progress" of "hand" is set to 0.4
      And the method "letGo" of "drawer" is called
      And 500 milliseconds pass
      Then the property "x" of "drawer" is 0
      When the property "progress" of "hand" is set to 0.2
      And the method "letGo" of "drawer" is called
      And 500 milliseconds pass
      Then the property "x" of "drawer" is -50
      And the log has no warnings

  @a11y
  Rule: Running on to an end follows reduced motion as the other animations do

    Background:
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          id: box; objectName: "box"; width: 50; height: 50
          AnimationController {
            objectName: "slide"
            animation: NumberAnimation { target: box; property: "x"; from: 0; to: 100; duration: 1000 }
          }
          AnimationController {
            objectName: "fade"
            animation: NumberAnimation { target: box; property: "opacity"; from: 1; to: 0; duration: 1000 }
          }
        }
        """

    Scenario: With reduced motion what slides is at the end in a frame
      When the method "completeToEnd" of "slide" is called
      And 50 milliseconds pass
      Then the property "x" of "box" is 100
      And the property "progress" of "slide" is 1

    Scenario: With reduced motion a fade takes at most 150 milliseconds
      When the method "completeToEnd" of "fade" is called
      And 75 milliseconds pass
      Then the property "opacity" of "box" is within 0.2 of 0.5
      When 100 milliseconds pass
      Then the property "opacity" of "box" is 0

    Scenario: With reduced motion a hand still moves it as far as it goes
      When the property "progress" of "slide" is set to 0.5
      Then the property "x" of "box" is 50
