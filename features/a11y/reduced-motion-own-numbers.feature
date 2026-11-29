# Sources:
#   https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html
#   https://doc.qt.io/qt-6/qaccessibilityhints.html#motionPreference-prop
#   docs/design/motion.md (reduced motion)
#   crates/ljos_quick/src/animation/motion.rs (what moves)
#   https://github.com/hal-c2/ljos-ui/issues/860
# A number an application declares is as often a progress, a colour mix or a
# shader's time as a place. Ours: it is movement only when a binding carries
# it into what moves (a place, a size, a scale, a turn), and then reduced
# motion has it at its end at once, as it does a slide. Otherwise it keeps its
# curve, at most 150 milliseconds long, as a fade does. Runs on Ljós only.

@ljos-only @a11y
Feature: Reduced motion and an application's own numbers
  With reduced motion a number the application declares still changes on
  its way when nothing it feeds moves, only quicker. One that a binding
  carries into a place, a size, a scale or a turn is movement: it is at its
  end at once, even when it also feeds a fade.

  Background:
    Given the system setting "reduced motion" is true

  Rule: A number nothing moves by keeps its change

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 300; height: 200
          property real progress: 0
          property real level: 0
          property real copied: 0
          property string log: ""
          onCopiedChanged: copier.x = copied * 100
          Text { objectName: "label"; text: Math.round(root.progress * 100) + "%" }
          Rectangle { id: copier; objectName: "copier"; width: 20; height: 20 }
          Behavior on level { NumberAnimation { duration: 1000 } }
          NumberAnimation {
            objectName: "fill"; target: root; property: "progress"; from: 0; to: 1; duration: 1000
            onStarted: root.log += "started "; onFinished: root.log += "finished "
          }
          NumberAnimation { objectName: "copy"; target: root; property: "copied"; from: 0; to: 1; duration: 1000 }
        }
        """

    Scenario: A progress number keeps its change, in at most 150 milliseconds
      When the method "start" of "fill" is called
      And 75 milliseconds pass
      Then the property "progress" of "root" is within 0.15 of 0.5
      And the property "running" of "fill" is true
      When 100 milliseconds pass
      Then the property "progress" of "root" is 1
      And the property "text" of "label" is "100%"
      And the property "running" of "fill" is false
      And the property "log" of "root" is "started finished "

    Scenario: A Behavior on a number nothing moves by keeps its change
      When the property "level" of "root" is set to 1
      And 75 milliseconds pass
      Then the property "level" of "root" is within 0.15 of 0.5
      When 100 milliseconds pass
      Then the property "level" of "root" is 1

    # Only bindings are followed: what a handler does with the number is the
    # handler's own, so the number itself keeps its change.
    Scenario: A number only a handler reads keeps its change
      When the method "start" of "copy" is called
      And 75 milliseconds pass
      Then the property "copied" of "root" is within 0.15 of 0.5
      And the property "running" of "copy" is true
      When 100 milliseconds pass
      Then the property "copied" of "root" is 1
      And the property "running" of "copy" is false

  Rule: A number a binding carries into what moves is movement

    Background:
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"; width: 300; height: 200
          property real place: 0
          property real both: 0
          property real far: 0
          property real near: far * 2
          property alias spot: dot.x
          Rectangle { objectName: "slider"; width: 20; height: 20; x: root.place * 100 }
          Rectangle { objectName: "mixed"; width: 20; height: 20; x: root.both * 100; opacity: 1 - root.both }
          Rectangle { objectName: "chained"; width: 20; height: 20; y: root.near * 50 }
          Rectangle { id: dot; objectName: "dot"; width: 20; height: 20 }
          QtObject { id: knob; objectName: "knob"; property real opacity: 0 }
          Rectangle { objectName: "pushed"; width: 20; height: 20; x: knob.opacity * 100 }
          NumberAnimation { objectName: "slide"; target: root; property: "place"; from: 0; to: 1; duration: 1000 }
          NumberAnimation { objectName: "blend"; target: root; property: "both"; from: 0; to: 1; duration: 1000 }
          NumberAnimation { objectName: "relay"; target: root; property: "far"; from: 0; to: 1; duration: 1000 }
          NumberAnimation { objectName: "aim"; target: root; property: "spot"; from: 0; to: 100; duration: 1000 }
          NumberAnimation { objectName: "push"; target: knob; property: "opacity"; from: 0; to: 1; duration: 1000 }
        }
        """

    Scenario: A number bound into a place is at its end at once
      When the method "start" of "slide" is called
      And 16 milliseconds pass
      Then the property "place" of "root" is 1
      And the property "x" of "slider" is 100
      And the property "running" of "slide" is false

    Scenario: A number that feeds a place and a fade is movement
      When the method "start" of "blend" is called
      And 16 milliseconds pass
      Then the property "both" of "root" is 1
      And the property "x" of "mixed" is 100
      And the property "opacity" of "mixed" is 0
      And the property "running" of "blend" is false

    Scenario: A number carried into a place through another number is movement
      When the method "start" of "relay" is called
      And 16 milliseconds pass
      Then the property "far" of "root" is 1
      And the property "y" of "chained" is 100
      And the property "running" of "relay" is false

    Scenario: An alias of a place is judged as the place
      When the method "start" of "aim" is called
      And 16 milliseconds pass
      Then the property "x" of "dot" is 100
      And the property "running" of "aim" is false

    # Its name is the application's to choose: an own number called opacity
    # is told by its bindings too.
    Scenario: An own number named opacity that a binding carries into a place is movement
      When the method "start" of "push" is called
      And 16 milliseconds pass
      Then the property "opacity" of "knob" is 1
      And the property "x" of "pushed" is 100
      And the property "running" of "push" is false
