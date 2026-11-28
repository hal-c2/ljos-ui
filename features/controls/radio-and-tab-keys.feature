# Sources:
#   https://www.w3.org/WAI/ARIA/apg/patterns/radio/
#   https://www.w3.org/WAI/ARIA/apg/patterns/tabs/
#   https://developer.mozilla.org/en-US/docs/Web/CSS/:focus-visible
#   https://doc.qt.io/qt-6/qml-qtquick-controls-radiobutton.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#visualFocus-prop
# Qt 6.11.2 (qml6, offscreen) does nothing on an arrow key in a radio group
# and shows no focus ring on the tab an arrow key moved to.

# A radio group is one stop of the keyboard whose arrows move the choice, as
# WAI-ARIA's radio group pattern says; a tab an arrow key moved to has the
# ring that a key move shows, as :focus-visible does on the web.
@qt-diverges
Feature: Arrow keys in a radio group and a tab bar
  Arrow keys move the choice through a group of radio buttons and show the
  focus ring on the tab they move to.

  Rule: Arrows move the checked radio button of a group

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 300; height: 300
          ButtonGroup { id: g; objectName: "g"; property int clicks: 0; onClicked: clicks++ }
          RadioButton { objectName: "a"; text: "A"; checked: true; focus: true; ButtonGroup.group: g }
          RadioButton { objectName: "b"; y: 40; text: "B"; ButtonGroup.group: g }
          RadioButton { objectName: "c"; y: 80; text: "C"; enabled: false; ButtonGroup.group: g }
          RadioButton { objectName: "d"; y: 120; text: "D"; ButtonGroup.group: g }
        }
        """

    Scenario: Down checks the next button and takes the focus there
      When the user presses "Down"
      Then the property "checked" of "b" is true
      And the property "checked" of "a" is false
      And the property "activeFocus" of "b" is true
      And the property "clicks" of "g" is 1

    Scenario: An arrow passes over a button that is not enabled
      When the user presses "Down"
      And the user presses "Down"
      Then the property "checked" of "d" is true

    Scenario: Up from the first button wraps to the last
      When the user presses "Up"
      Then the property "checked" of "d" is true

    Scenario: Right moves on and Left moves back
      When the user presses "Right"
      And the user presses "Left"
      Then the property "checked" of "a" is true
      And the property "activeFocus" of "a" is true

  Rule: Arrows move through radio buttons that share a parent

    Scenario: Radio buttons of one parent move as a group
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Column {
          RadioButton { objectName: "a"; text: "A"; checked: true; focus: true }
          RadioButton { objectName: "b"; text: "B" }
        }
        """
      When the user presses "Down"
      Then the property "checked" of "b" is true
      And the property "activeFocus" of "b" is true

  Rule: The tab an arrow key moves to shows the focus ring

    Scenario: Right moves the focus ring to the next tab
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 100
          TabBar {
            objectName: "bar"; width: 300
            TabButton { objectName: "one"; text: "One"; focus: true }
            TabButton { objectName: "two"; text: "Two" }
          }
        }
        """
      When the user clicks the "tab" "One"
      And the user presses "Right"
      Then the property "currentIndex" of "bar" is 1
      And the property "activeFocus" of "two" is true
      And the property "visualFocus" of "two" is true
