# Sources:
#   docs/design/motion.md (reduced motion)
#   crates/ljos_quick/src/animation/motion.rs (what moves)
#   https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html
# A number an application declares may well place something (a binding
# makes an `x` of it), and shown at once it hides nothing, so reduced motion
# treats it as one that moves. A component whose number only fades lets an
# opacity carry it. Runs on Ljós only.

@ljos-only @a11y
Feature: Reduced motion and an application's own numbers
  With reduced motion an animation of a number the application declares is
  at its end at once, as a slide is. One that only fades something follows
  an opacity, which still fades, in at most 150 milliseconds.

  Background:
    Given the system setting "reduced motion" is true
    And the QML:
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"
        property real f: 1
        Item { id: carrier; opacity: 1 }
        property real faded: carrier.opacity
        NumberAnimation { objectName: "own"; target: root; property: "f"; from: 0; to: 1; duration: 150 }
        NumberAnimation { objectName: "carried"; target: carrier; property: "opacity"; from: 0; to: 1; duration: 150 }
      }
      """

  Scenario: An animation of a number of the application's own is at its end at once
    When the method "start" of "own" is called
    And 60 milliseconds pass
    Then the property "f" of "root" is 1

  Scenario: A number that follows an opacity still fades
    When the method "start" of "carried" is called
    And 75 milliseconds pass
    Then the property "faded" of "root" is within 0.15 of 0.5
    When 100 milliseconds pass
    Then the property "faded" of "root" is 1
