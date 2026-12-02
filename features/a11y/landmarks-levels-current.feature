# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html
#   https://www.w3.org/TR/wai-aria-1.2/#landmark_roles
#   https://www.w3.org/TR/wai-aria-1.2/#aria-level
#   https://www.w3.org/TR/wai-aria-1.2/#aria-current
#   docs/ARCHITECTURE.md (section 14)
# Qt's Accessible has none of these: the landmark roles, `Accessible.level` and
# `Accessible.current` are Ljós's, so the scenarios run on Ljós only.

@ljos-only @a11y
Feature: Landmarks, levels and the current item
  A screen reader lists the landmarks of a window and goes straight to
  one: the banner, the main content, a navigation, the content information
  at the foot, a search. A heading, a row of a tree or a list inside a list
  says how deep it is, and the link to the page that is shown says that it
  is the current one.

  Scenario Outline: An item with the role <role> is a <told as> landmark
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        width: 200; height: 100
        Rectangle {
          width: 80; height: 30
          Accessible.role: Accessible.<role>
          Accessible.name: "It"
        }
      }
      """
    Then the accessibility tree has a "<told as>" named "It"

    Examples:
      | role        | told as     |
      | Banner      | banner      |
      | Main        | main        |
      | Navigation  | navigation  |
      | ContentInfo | contentinfo |
      | Search      | search      |

  Scenario: A heading says its level
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        width: 200; height: 100
        Text {
          text: "Settings"
          Accessible.role: Accessible.Heading
          Accessible.level: 2
        }
      }
      """
    Then the "heading" named "Settings" is at level 2

  Scenario: An item that says no level has none
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        width: 200; height: 100
        Text { text: "Settings"; Accessible.role: Accessible.Heading }
      }
      """
    Then the "heading" named "Settings" has no level

  Scenario: The link of the page that is shown is the current one
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        width: 200; height: 100
        Rectangle {
          objectName: "nav"
          width: 200; height: 60
          Accessible.role: Accessible.Navigation
          Accessible.name: "Pages"
          Text { text: "Home"; Accessible.role: Accessible.Link; Accessible.current: true }
          Text { y: 30; text: "About"; Accessible.role: Accessible.Link }
        }
      }
      """
    Then the "link" named "Home" is current
    And the "link" named "About" is not current
    And the "link" named "Home" is inside the "navigation" named "Pages"

  Scenario: An item that stops being the current one says so
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        width: 200; height: 100
        Text {
          objectName: "step"
          text: "Payment"
          Accessible.role: Accessible.ListItem
          Accessible.current: true
        }
      }
      """
    When the property "Accessible.current" of "step" is set to false
    Then the "listitem" named "Payment" is not current
