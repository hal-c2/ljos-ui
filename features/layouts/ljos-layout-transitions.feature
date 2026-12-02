# Sources:
#   docs/DIALECT.md (Ljós's own API)
#   docs/design/motion.md (reduced motion)
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#move-prop
#   https://doc.qt.io/qt-6/qml-qtquick-row.html#add-prop
# `Ljos.Layout`'s Row, Column, Box and Grid run a positioner's transitions
# (features/layouts/positioner-transitions.feature is Qt's): the arrangement
# is Ljós's own, so these run on Ljós only.

@ljos-only
Feature: Transitions of Ljós's arrangement
  A Row, Column, Box or Grid of Ljós's API runs `move` for a child it
  places somewhere else, so that its siblings slide into the room one
  left, and `add` for one that joins it later. With reduced motion the
  slide is at its end at once, and a fade in the same transition still
  fades.

  Rule: Siblings slide into the room one left, and one that joins fades in

    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          objectName: "root"
          Row {
            objectName: "row"
            spacing: 10
            move: Transition { NumberAnimation { properties: "x"; duration: 200; easing.type: Easing.InOutCubic } }
            add: Transition { NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: 100 } }
            Rectangle { objectName: "a"; width: 40; height: 40 }
            Rectangle { objectName: "b"; width: 40; height: 40 }
            Rectangle { objectName: "c"; visible: false; width: 40; height: 40 }
          }
        }
        """

    Scenario: A sibling slides into the room one left
      Then the property "x" of "b" is 50
      When the property "visible" of "a" is set to false
      And 100 milliseconds pass
      Then the property "x" of "b" is within 10 of 25
      When 150 milliseconds pass
      Then the property "x" of "b" is 0

    Scenario: A child that joins fades in where it is placed
      When the property "visible" of "c" is set to true
      Then the property "x" of "c" is 100
      When 50 milliseconds pass
      Then the property "opacity" of "c" is within 0.2 of 0.5
      When 100 milliseconds pass
      Then the property "opacity" of "c" is 1

  Rule: Each arrangement runs them, and one without runs none

    Scenario: A Column runs its move as a Row does
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          objectName: "col"
          move: Transition { NumberAnimation { properties: "y"; duration: 200; easing.type: Easing.InOutCubic } }
          Rectangle { objectName: "a"; width: 40; height: 40 }
          Rectangle { objectName: "b"; width: 40; height: 40 }
        }
        """
      When the property "visible" of "a" is set to false
      And 100 milliseconds pass
      Then the property "y" of "b" is within 10 of 20
      When 150 milliseconds pass
      Then the property "y" of "b" is 0

    # The index a move gives counts the children still there, as a
    # positioner's does: one gone takes no place in it.
    Scenario: A move's index counts only the children still there
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Ui
        import Ljos.Layout
        Item {
          id: root
          objectName: "root"
          property int b: -1
          property int c: -1
          Row {
            move: Transition {
              id: mv
              ScriptAction {
                script: {
                  const name = mv.ViewTransition.item.objectName
                  if (name === "b") root.b = mv.ViewTransition.index
                  if (name === "c") root.c = mv.ViewTransition.index
                }
              }
            }
            Rectangle { objectName: "a"; width: 40; height: 40 }
            Rectangle { objectName: "b"; width: 40; height: 40 }
            Rectangle { objectName: "c"; width: 40; height: 40 }
          }
        }
        """
      When the object "a" is destroyed
      And 50 milliseconds pass
      Then the property "b" of "root" is 0
      And the property "c" of "root" is 1

    Scenario: Without transitions a child is placed at once
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Row {
          Rectangle { objectName: "a"; width: 40; height: 40 }
          Rectangle { objectName: "b"; width: 40; height: 40 }
        }
        """
      When the property "visible" of "a" is set to false
      Then the property "x" of "b" is 0

  Rule: Reduced motion reduces the movement, and never everything

    Background:
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Item {
          objectName: "root"
          Row {
            objectName: "row"
            spacing: 10
            move: Transition { NumberAnimation { properties: "x"; duration: 200; easing.type: Easing.InOutCubic } }
            add: Transition { NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: 100 } }
            Rectangle { objectName: "a"; width: 40; height: 40 }
            Rectangle { objectName: "b"; width: 40; height: 40 }
            Rectangle { objectName: "c"; visible: false; width: 40; height: 40 }
          }
        }
        """

    Scenario: With reduced motion the slide is at its end at once
      When the property "visible" of "a" is set to false
      And 20 milliseconds pass
      Then the property "x" of "b" is 0

    Scenario: With reduced motion a child that joins still fades
      When the property "visible" of "c" is set to true
      And 40 milliseconds pass
      Then the property "opacity" of "c" is within 0.25 of 0.4
      When 150 milliseconds pass
      Then the property "opacity" of "c" is 1
