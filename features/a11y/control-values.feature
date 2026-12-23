# Sources:
#   https://www.w3.org/TR/wai-aria-1.2/#combobox
#   https://www.w3.org/TR/wai-aria-1.2/#aria-valuetext
#   https://www.w3.org/WAI/ARIA/apg/patterns/spinbutton/
#   https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html#displayText-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-spinbox.html#displayText-prop
#   docs/ARCHITECTURE.md (section 14)
# The Qt oracle cannot read the accessibility tree through QML alone, so
# these scenarios run on Ljós only.

@ljos-only @a11y
Feature: What a control holds is told as its value
  A screen reader says what a control is, what it is called and what it
  holds. The value is the control's own, whichever style draws it: the
  text a combo box or a spin box shows, the row a tumbler is at, the
  number of a slider. An application that says the value in words of its
  own, in `valueText`, is heard instead.

  Rule: Every style's controls tell their value

    Scenario Outline: A control named by the application tells its choice, text or row in <module>
      Given the QML:
        """qml
        import QtQuick
        import <module>
        Item {
          width: 400; height: 400
          ComboBox { objectName: "combo"; Accessible.name: "Size"; model: ["Small", "Medium"]; currentIndex: 1 }
          SpinBox { objectName: "spin"; y: 60; Accessible.name: "Weight"; value: 7; textFromValue: v => v + " kg" }
          TextField { objectName: "field"; y: 120; Accessible.name: "City"; text: "Oslo" }
        }
        """
      And an assistive technology is listening
      Then the "combobox" named "Size" has the value "Medium"
      And the "spinbutton" named "Weight" has the value "7 kg"
      And the "spinbutton" named "Weight" is at 7 in the range 0 to 99
      And the "textinput" named "City" has the value "Oslo"
      When the property "currentIndex" of "combo" is set to 0
      And the property "value" of "spin" is set to 8
      Then the "combobox" named "Size" has the value "Small"
      And the "spinbutton" named "Weight" has the value "8 kg"

      Examples:
        | module                        |
        | QtQuick.Controls.Basic        |
        | QtQuick.Controls.Fusion       |
        | QtQuick.Controls.Material     |
        | QtQuick.Controls.Universal    |
        | QtQuick.Controls.Windows      |
        | QtQuick.Controls.macOS        |
        | QtQuick.Controls.iOS          |
        | QtQuick.Controls.FluentWinUI3 |
        | Ljos.Controls                 |
        | Ljos.Controls.Basic           |
        | Ljos.Controls.Fluent          |
        | Ljos.Controls.iOS             |

    Scenario Outline: A control that shows a number between two ends tells it in <module>
      Given the QML:
        """qml
        import QtQuick
        import <module>
        Item {
          width: 400; height: 400
          Slider { objectName: "slider"; Accessible.name: "Volume"; to: 10; value: 4 }
          ProgressBar { objectName: "bar"; y: 60; Accessible.name: "Copying"; value: 0.25 }
        }
        """
      And an assistive technology is listening
      Then the "slider" named "Volume" is at 4 in the range 0 to 10
      And the "progressindicator" named "Copying" is at 0.25 in the range 0 to 1

      Examples:
        | module                        |
        | QtQuick.Controls.Basic        |
        | QtQuick.Controls.Fusion       |
        | QtQuick.Controls.Material     |
        | QtQuick.Controls.Universal    |
        | QtQuick.Controls.Windows      |
        | QtQuick.Controls.macOS        |
        | QtQuick.Controls.iOS          |
        | QtQuick.Controls.FluentWinUI3 |
        | Ljos.Controls                 |
        | Ljos.Controls.Basic           |
        | Ljos.Controls.Fluent          |
        | Ljos.Controls.iOS             |

  Rule: What the application says comes first

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          ComboBox {
            objectName: "combo"; Accessible.name: "Size"; model: ["S", "M"]
            property string valueText: currentIndex === 0 ? "Small" : ""
          }
          SpinBox {
            objectName: "spin"; y: 60; Accessible.name: "Stars"; value: 1
            property string valueText: value === 1 ? "one star" : value + " stars"
          }
          Slider {
            objectName: "slider"; y: 120; Accessible.name: "Speed"; to: 2; value: 1
            property string valueText: ["Slow", "Medium", "Fast"][value]
          }
        }
        """
      And an assistive technology is listening

    Scenario: Words of the application's own are the value
      Then the "combobox" named "Size" has the value "Small"
      And the "spinbutton" named "Stars" has the value "one star"
      And the "slider" named "Speed" has the value "Medium"
      And the "slider" named "Speed" is at 1 in the range 0 to 2

    Scenario: The words follow what they are made of
      When the property "value" of "spin" is set to 3
      And the property "value" of "slider" is set to 2
      Then the "spinbutton" named "Stars" has the value "3 stars"
      And the "slider" named "Speed" has the value "Fast"

    Scenario: Where the application says nothing the control's own text is the value
      When the property "currentIndex" of "combo" is set to 1
      Then the "combobox" named "Size" has the value "M"

  Rule: An item of the application's own that is a combo box says its value

    Scenario: An item with the role of a combo box says its valueText
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 300; height: 200
          Rectangle {
            objectName: "pick"; width: 120; height: 20
            property string valueText: "Medium"
            Accessible.role: Accessible.ComboBox; Accessible.name: "Size"
          }
          Rectangle {
            y: 40; width: 120; height: 20
            property string valueText: "Medium"
            Accessible.role: Accessible.Button; Accessible.name: "Buy"
          }
        }
        """
      And an assistive technology is listening
      Then the "combobox" named "Size" has the value "Medium"
      And the "button" named "Buy" has the value ""
      When the property "valueText" of "pick" is set to "Large"
      Then the "combobox" named "Size" has the value "Large"
