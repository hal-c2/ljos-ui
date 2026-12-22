# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   features/controls/implicit-size-own-parts.feature
# The same sizes in Ljós's own modules, whose look is not Qt's: the parts here
# are bigger than any of the style's own numbers.

@ljos-only
Feature: A control of Ljós's own modules is as big as the parts it is given
  Ljos.Controls and Ljos.Controls.Basic have an AbstractButton and a
  Container for an application that draws all of a control itself. They
  draw nothing, and are as big as their parts ask, as every other control
  of the modules is.

  Rule: The content item and the background count, with what is round them

    Scenario Outline: <type> of <module> is as big as its content item with its paddings
      Given the QML:
        """ljos
        import Ljos.Ui
        import <module>
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftPadding: 5; rightPadding: 9; topPadding: 1; bottomPadding: 3
            background: Item { }
            contentItem: Item { implicitWidth: 323; implicitHeight: 147 }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 337
      And the property "implicitHeight" of "it" is 151

      Examples:
        | module              | type           |
        | Ljos.Controls       | AbstractButton |
        | Ljos.Controls       | Container      |
        | Ljos.Controls       | Menu           |
        | Ljos.Controls       | ScrollView     |
        | Ljos.Controls       | Tumbler        |
        | Ljos.Controls.Basic | AbstractButton |
        | Ljos.Controls.Basic | Container      |
        | Ljos.Controls.Basic | Tumbler        |

    Scenario Outline: <type> of <module> is as big as its background with its insets
      Given the QML:
        """ljos
        import Ljos.Ui
        import <module>
        Item {
          width: 900; height: 700
          <type> {
            objectName: "it"
            leftInset: 5; rightInset: 9; topInset: 1; bottomInset: 3
            background: Item { implicitWidth: 451; implicitHeight: 261 }
          }
        }
        """
      Then the property "implicitWidth" of "it" is 465
      And the property "implicitHeight" of "it" is 265

      Examples:
        | module              | type           |
        | Ljos.Controls       | AbstractButton |
        | Ljos.Controls       | Container      |
        | Ljos.Controls.Basic | AbstractButton |
        | Ljos.Controls.Basic | Container      |

  Rule: A property that holds any control is an AbstractControl

    Scenario: A button is held as the control it is
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls as Controls
        Item {
          objectName: "root"
          property Controls.AbstractControl held: button
          Controls.Button { id: button; text: "Save" }
        }
        """
      Then the property "held.text" of "root" is "Save"
