# Sources:
#   docs/design/README.md (the design rules and how each is checked)
#   https://www.w3.org/TR/WCAG22/#contrast-minimum
#   https://doc.qt.io/qt-6/qstylehints.html#colorScheme-prop
# The design audit is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @a11y
Feature: The design audit in a dark colour scheme
  The design audit puts the window in a dark colour scheme and looks at
  it as the user would see it there: every colour has followed the scheme,
  and what the switch started has run to its end. Reduced motion, which the
  audit turns on, reduces movement; a colour still fades, and the audit
  waits for it instead of reading the colours half way.

  Scenario: Text in a window's palette colours is light on dark
    Given the QML:
      """ljos
      import Ljos.Ui
      Window {
        width: 200; height: 80; visible: true
        color: palette.window
        Text { anchors.centerIn: parent; text: "Hello"; color: palette.windowText }
      }
      """
    When the design audit runs in a dark colour scheme
    Then the design audit does not report "color-text-contrast"

  Scenario: The current tab of a tab bar is read once its colour has faded
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      import Ljos.Controls
      Column {
        width: 300
        TabBar {
          width: parent.width
          TabButton { text: "Inbox" }
          TabButton { text: "Sent" }
        }
      }
      """
    When the design audit runs in a dark colour scheme
    Then the design audit does not report "color-text-contrast"

  Scenario: A colour that fades into the scheme is read where it ends
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Design
      Rectangle {
        width: 300; height: 80
        fill: Colors.surfaceRaised
        Behavior on fill { ColorAnimation { duration: 150 } }
        Text { anchors.centerIn: parent; text: "Hi"; color: Colors.text }
      }
      """
    When the design audit runs in a dark colour scheme
    Then the design audit does not report "color-text-contrast"

  Scenario: A control's own background is dark under its light label
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Controls
      ApplicationWindow {
        width: 240; height: 120; visible: true
        Button {
          x: 16; y: 16
          text: "Save note"
          background: Rectangle {
            implicitWidth: 100; implicitHeight: 40
            fill: palette.button
          }
        }
      }
      """
    When the design audit runs in a dark colour scheme
    Then the design audit does not report "color-text-contrast"

  # Issue #1087: the current tab kept the dark scheme's text at the light
  # point after it, because the fade back was read half way too.
  Scenario: The scheme a point set does not reach the points after it
    Given the QML:
      """ljos
      import Ljos.Ui
      import Ljos.Layout
      import Ljos.Controls
      Column {
        width: 300
        TabBar {
          width: parent.width
          TabButton { text: "Inbox" }
          TabButton { text: "Sent" }
        }
      }
      """
    When the design audit runs over the matrix "full"
    Then the design audit does not report "color-text-contrast"
