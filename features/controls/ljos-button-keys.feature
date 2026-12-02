# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-abstractbutton.html
#   https://www.w3.org/WAI/ARIA/apg/patterns/button/
#   https://www.w3.org/WAI/ARIA/apg/patterns/checkbox/
#   docs/DIALECT.md (section 4.16)
# Qt's buttons take Space alone (features/controls/button-keys.feature), and so do those of
# Ljos.Controls.Basic, which a file lowered from Qt imports. Return and Enter on the buttons of
# Ljós's own style are Ljós's, so these scenarios run on Ljós only.

@ljos-only
Feature: Return and Enter press the buttons of Ljós's own style
  WAI-ARIA's pattern for a button has Return and Enter press it as Space
  does. The buttons of Ljos.Controls that do something when pressed say
  pressesOnEnter, and so does a button of an application's own that asks
  for it; a check box, a switch and a radio button keep to Space, as
  their patterns do.

  Scenario Outline: <key> presses a <control>, lets it go and clicks it
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      Item {
        width: 300; height: 200
        <control> {
          objectName: "button"
          text: "Go"
          focus: true
          property string said: ""
          onPressed: said += "pressed."
          onReleased: said += "released."
          onClicked: said += "clicked."
        }
      }
      """
    When the user presses "<key>"
    Then the property "said" of "button" is "pressed.released.clicked."

    Examples:
      | control      | key    |
      | Button       | Return |
      | Button       | Enter  |
      | Button       | Space  |
      | ToolButton   | Return |
      | RoundButton  | Return |
      | TabButton    | Return |
      | ItemDelegate | Return |

  Scenario Outline: Return does not press a <control>, and goes on to the items it is in
    Given the QML:
      """ljos
      import Ljos.Ui
      import <module>
      Item {
        id: root
        objectName: "root"
        width: 300; height: 200
        property string said: ""
        Keys.onPressed: said += "key."
        <control> { text: "Go"; focus: true; onClicked: root.said += "clicked." }
      }
      """
    When the user presses "Return"
    Then the property "said" of "root" is "key."

    Examples:
      | control     | module              |
      | CheckBox    | Ljos.Controls       |
      | Switch      | Ljos.Controls       |
      | RadioButton | Ljos.Controls       |
      | Button      | Ljos.Controls.Basic |

  Scenario: A button of an application's own presses on Return when it says so
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      Item {
        width: 300; height: 200
        AbstractButton {
          objectName: "button"
          width: 60; height: 30
          focus: true
          pressesOnEnter: true
          property int clicks: 0
          onClicked: clicks++
        }
      }
      """
    When the user presses "Return"
    Then the property "clicks" of "button" is 1

  Scenario: A key that went down on the button is the one whose release clicks it
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      Item {
        width: 300; height: 200
        Button { objectName: "button"; text: "Go"; focus: true; property int clicks: 0; onClicked: clicks++ }
      }
      """
    When the user keeps "Space" down
    And the user lets go of "Return"
    Then the property "clicks" of "button" is 0
    And the property "pressed" of "button" is true

  Scenario: A press that Return began ends on Return though the button no longer presses on it
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      Item {
        width: 300; height: 200
        Button {
          objectName: "button"
          text: "Go"
          focus: true
          property int clicks: 0
          onPressed: pressesOnEnter = false
          onClicked: clicks++
        }
      }
      """
    When the user presses "Return"
    Then the property "pressed" of "button" is false
    And the property "clicks" of "button" is 1
