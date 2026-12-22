# Sources:
#   docs/DIALECT.md §4.9 and §4.14 (the Animators are Ljos.Ui's as they are)
#   https://github.com/hal-c2/ljos-ui/issues/1640
#   https://doc.qt.io/qt-6/qml-qtquick-animator.html
#   https://doc.qt.io/qt-6/qml-qtquick-opacityanimator.html
#   https://doc.qt.io/qt-6/qml-qtquick-xanimator.html
#   https://doc.qt.io/qt-6/qml-qtquick-yanimator.html
#   https://doc.qt.io/qt-6/qml-qtquick-scaleanimator.html
#   https://doc.qt.io/qt-6/qml-qtquick-rotationanimator.html
#   https://doc.qt.io/qt-6/qml-qtquick-uniformanimator.html
# `Ljos.Ui` is Ljós's own module, so nothing here runs on Qt. What each of these files does as it is
# written, on Qt too, is features/animation/animator.feature. A file the pass kept would still have
# a Rectangle's `color`: its `fill` is what says that the file was lowered.

@ljos-only
Feature: Animators in Ljós's API
  An animator moves the picture of its target and writes the property
  once, when it ends. Ljós's API has Qt's animators as they are, so a
  file lowered to it draws the same, and a script that reads the
  property while one runs reads the same old value.

  Rule: A lowered animator writes its property when it ends

    Scenario Outline: Lowered, a property keeps its old value while its animator runs
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 400; height: 400
          property int changes: 0
          Rectangle {
            objectName: "box"; width: 50; height: 50; color: "#204060"
            on<Changed>: root.changes++
            <Animator> on <property> { from: 1; to: 3; duration: 400 }
          }
        }
        """
      Then the property "fill" of "box" is "#204060"
      When 200 milliseconds pass
      Then the property "<property>" of "box" is <before>
      And the property "changes" of "root" is 0
      When 1 second passes
      Then the property "<property>" of "box" is 3
      And the property "changes" of "root" is 1

      Examples:
        | Animator         | property | Changed         | before |
        | XAnimator        | x        | XChanged        | 0      |
        | YAnimator        | y        | YChanged        | 0      |
        | ScaleAnimator    | scale    | ScaleChanged    | 1      |
        | RotationAnimator | rotation | RotationChanged | 0      |

    Scenario: Lowered, an item that fades in reads its old opacity until it is there
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: box; objectName: "box"; width: 100; height: 100; color: "#204060"
          property int changes: 0
          onOpacityChanged: changes++
          OpacityAnimator { objectName: "fade"; target: box; from: 1; to: 0.2; duration: 400 }
        }
        """
      When the method "start" of "fade" is called
      And 200 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "opacity" of "box" is 1
      And the property "changes" of "box" is 0
      When 1 second passes
      Then the property "opacity" of "box" is within 0.0001 of 0.2
      And the property "changes" of "box" is 1

    Scenario: Lowered, a shader's uniform keeps its old value until its animator ends
      Given Qt QML is lowered to the Ljós API
      And the file "tint.frag":
        """
        #version 440
        layout(location = 0) out vec4 fragColor;
        layout(std140, binding = 0) uniform buf { mat4 qt_Matrix; float qt_Opacity; float amount; };
        void main() { fragColor = vec4(amount) * qt_Opacity; }
        """
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "back"; width: 60; height: 60; color: "#204060"
          ShaderEffect {
            objectName: "fx"; width: 40; height: 40
            property real amount: 0.25
            fragmentShader: "tint.frag.qsb"
            UniformAnimator on amount { uniform: "amount"; from: 0; to: 1; duration: 400 }
          }
        }
        """
      When 200 milliseconds pass
      Then the property "fill" of "back" is "#204060"
      And the property "amount" of "fx" is 0.25
      When 1 second passes
      Then the property "amount" of "fx" is 1

    Scenario: Lowered, the picture moves and the property does not
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          objectName: "back"; width: 400; height: 400; color: "#ffffff"
          Rectangle {
            objectName: "mover"; y: 150; width: 50; height: 50; color: "#000000"
            XAnimator on x { from: 0; to: 300; duration: 4000 }
          }
        }
        """
      When 2 seconds pass
      Then the property "fill" of "back" is "#ffffff"
      And the property "x" of "mover" is 0
      And the pixel at 25, 175 of the window is "#ffffff"
      And the pixel at 175, 175 of the window is "#000000"
      When 3 seconds pass
      Then the property "x" of "mover" is 300
      And the pixel at 325, 175 of the window is "#000000"

  Rule: A lowered animator runs in a Behavior, a Transition and a group

    Background:
      Given Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: box; objectName: "box"; width: 50; height: 50; color: "#204060"
          property int changes: 0
          onXChanged: changes++; onRotationChanged: changes++; onScaleChanged: changes++
          Behavior on x { XAnimator { duration: 400 } }
          SequentialAnimation {
            objectName: "turn"
            RotationAnimator { target: box; to: 90; duration: 200; direction: RotationAnimator.Shortest }
            ScaleAnimator { target: box; to: 2; duration: 200 }
          }
          states: State { name: "gone"; PropertyChanges { target: box; opacity: 0 } }
          transitions: Transition { OpacityAnimator { duration: 400 } }
        }
        """

    Scenario: Lowered, a Behavior with an animator holds the old value until it ends
      When the property "x" of "box" is set to 200
      And 200 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is 0
      When 1 second passes
      Then the property "x" of "box" is 200
      And the property "changes" of "box" is 1

    Scenario: Lowered, a Transition with an animator writes the property when it ends
      When the property "state" of "box" is set to "gone"
      And 200 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "opacity" of "box" is 1
      When 1 second passes
      Then the property "opacity" of "box" is 0

    Scenario: Lowered, animators in a SequentialAnimation each write their property once
      When the method "start" of "turn" is called
      And 100 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "rotation" of "box" is 0
      When 1 second passes
      Then the property "rotation" of "box" is 90
      And the property "scale" of "box" is 2
      And the property "changes" of "box" is 2

  Rule: A file written in Ljós's API has the animators

    Scenario: A file of Ljos.Ui fades and turns with animators
      Given the QML:
        """ljos
        import Ljos.Ui
        Rectangle {
          objectName: "box"; width: 50; height: 50; fill: "#204060"
          OpacityAnimator on opacity { from: 0; to: 0.5; duration: 200 }
          RotationAnimator on rotation { from: 0; to: 90; duration: 200; direction: RotationAnimator.Clockwise }
        }
        """
      When 100 milliseconds pass
      Then the property "opacity" of "box" is 1
      And the property "rotation" of "box" is 0
      When 1 second passes
      Then the property "opacity" of "box" is 0.5
      And the property "rotation" of "box" is 90
      And the log has no warnings

  @a11y
  Rule: A lowered animator follows reduced motion as the other animations do

    Background:
      Given the system setting "reduced motion" is true
      And Qt QML is lowered to the Ljós API
      And the QML:
        """qml
        import QtQuick
        Rectangle {
          id: box; objectName: "box"; width: 50; height: 50; color: "#204060"
          XAnimator { objectName: "slide"; target: box; from: 0; to: 100; duration: 1000 }
          OpacityAnimator { objectName: "fade"; target: box; from: 1; to: 0; duration: 1000 }
        }
        """

    Scenario: With reduced motion an animator that slides is at its end at once
      When the method "start" of "slide" is called
      And 16 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "x" of "box" is 100
      And the property "running" of "slide" is false

    Scenario: With reduced motion an animator still fades, in at most 150 milliseconds
      When the method "start" of "fade" is called
      And 75 milliseconds pass
      Then the property "fill" of "box" is "#204060"
      And the property "running" of "fade" is true
      And the property "opacity" of "box" is 1
      When 100 milliseconds pass
      Then the property "running" of "fade" is false
      And the property "opacity" of "box" is 0
