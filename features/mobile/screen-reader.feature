# Sources:
#   https://developer.android.com/guide/topics/ui/accessibility/custom-views
#   https://developer.android.com/reference/android/view/accessibility/AccessibilityNodeInfo
#   https://developer.android.com/reference/android/view/View.AccessibilityDelegate
#   https://developer.android.com/reference/android/accessibilityservice/AccessibilityService
#   https://developer.android.com/training/testing/other-components/ui-automator
#   https://doc.qt.io/qt-6/qml-qtquick-accessible.html
#   docs/ARCHITECTURE.md (§14: one tree for every assistive technology)
#   docs/spikes/01-android-ime-accesskit.md (§5: what TalkBack reads)
#   https://github.com/hal-c2/ljos-ui/issues/617
# On a phone a screen reader (TalkBack) reads the application through the
# system's accessibility services, as UI Automator does: the tree these
# scenarios read is the system's, not the application's own. Its roles are
# the Android classes the nodes are given, named here as Ljós names them
# (a Button is a "button", an EditText a "textinput", a CheckBox a
# "checkbox"). The desktop's screen readers read the same tree: a11y/.
# What a screen reader asks of a node goes through the system too, from a
# service in a process of its own, as TalkBack's requests do: the system
# hands each to the application's node, which takes a press, a move of the
# focus, a step or a value of a range, and a selection of text (AccessKit's
# Android adapter takes no other).
@ljos-only @android
Feature: A screen reader on a phone reads the application
  TalkBack and the system's other accessibility services see the
  application's controls by their roles and names, with their states and
  their text, and nothing of what is hidden until it is shown. What they
  ask of a control, it does.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Window {
        id: w; objectName: "w"; visible: true
        property int sent: 0
        Column {
          Button { text: "Send"; onClicked: w.sent++ }
          CheckBox { text: "Subscribe"; checked: true }
          TextField { objectName: "message"; Accessible.name: "Message"; text: "hello" }
          Slider {
            objectName: "volume"; Accessible.name: "Volume"
            from: 0; to: 10; stepSize: 1; value: 5
          }
          Button { objectName: "later"; text: "Later"; visible: false }
        }
      }
      """
    And an assistive technology is listening

  Scenario: A screen reader finds a button by its name
    Then the accessibility tree has a "button" named "Send"

  Scenario: A checked box is read as checked
    Then the "checkbox" named "Subscribe" is checked

  Scenario: A field's text is read with its name
    Then the "textinput" named "Message" has the value "hello"

  Scenario: What is hidden is not read until it is shown
    Then the accessibility tree has no "button" named "Later"
    When the property "visible" of "later" is set to true
    Then the accessibility tree has a "button" named "Later"

  Scenario: A screen reader presses a button
    When an assistive technology asks the "button" named "Send" to press
    Then the property "sent" of "w" is 1

  Scenario: A screen reader moves the focus to a field
    When an assistive technology focuses the "textinput" named "Message"
    Then the property "activeFocus" of "message" is true

  Scenario Outline: A screen reader changes a slider's value
    When an assistive technology asks the "slider" named "Volume" to <request>
    Then the property "value" of "volume" is <value>

    Examples:
      | request          | value |
      | increase         | 6     |
      | decrease         | 4     |
      | take the value 2 | 2     |

  Scenario: A screen reader selects part of a field's text
    When an assistive technology selects characters 1 to 3 of the "textinput" named "Message"
    Then the property "selectionStart" of "message" is 1
    And the property "selectionEnd" of "message" is 3
