# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/
#   https://doc.qt.io/qt-6/qml-qtquick-controls-splitview.html
#   https://doc.qt.io/qt-6/qml-qtquick-layoutmirroring.html
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with,
# and Qt's handles take no keyboard, so every scenario is `@ljos-only`.

@ljos-only
Feature: Ljós's own split view
  The split view of Ljos.Controls lays its panes out as any split view
  does, and each handle between two is a window splitter: the keyboard
  comes to it with Tab, a screen reader reads it as a separator whose value
  is where it is, as a share of the view, and the keys move it. Left and
  Right move it in a row, the other way round when the row reads from the
  right, Up and Down in a column. Home and End take it as far as the pane
  it resizes can go, and Enter folds that pane up to its least and opens
  it again. A drag follows the pointer with no animation; folding and
  opening move the handle over a short while, and with reduced motion the
  pane is at its end at once while the handle still fades to show it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls
      import Ljos.Design
      Item {
        objectName: "root"; width: 400; height: 300
        Component.onCompleted: Theme.accent = "#0066cc"
        property bool rtl: false
        property bool column: false
        SplitView {
          objectName: "sv"; anchors.fill: parent
          orientation: column ? Qt.Vertical : Qt.Horizontal
          LayoutMirroring.enabled: rtl
          Rectangle {
            objectName: "a"; implicitWidth: 100; implicitHeight: 100
            SplitView.minimumWidth: 50; SplitView.maximumWidth: 200
            SplitView.minimumHeight: 50; SplitView.maximumHeight: 200
          }
          Rectangle { objectName: "b"; SplitView.fillWidth: true; SplitView.fillHeight: true }
        }
      }
      """

  Scenario: A handle is a separator that says where it is
    When 100 milliseconds pass
    Then the property "width" of "a" is 100
    And the property "x" of "b" is 108
    And the "separator" named "Resize" is at 25 in the range 12.5 to 50

  Scenario: Tab takes the keyboard to a handle, which shows a ring
    Then the property "visible" of "focusRing" is false
    When the user presses "Tab"
    Then the accessibility tree's focus is the "separator" named "Resize"
    And the property "visible" of "focusRing" is true

  Scenario: The arrow keys move a handle of a row
    When the user presses "Tab"
    And the user presses "Right"
    Then the property "width" of "a" is 116
    And the "separator" named "Resize" is at 29 in the range 12.5 to 50
    When the user presses "Left"
    And the user presses "Left"
    Then the property "width" of "a" is 84

  Scenario: A row that reads from the right is laid out and moved from the right
    When the property "rtl" of "root" is set to true
    And 100 milliseconds pass
    Then the property "x" of "a" is 300
    And the property "x" of "b" is 0
    When the user presses "Tab"
    And the user presses "Left"
    Then the property "width" of "a" is 116
    And the property "x" of "a" is 284

  Scenario: The arrow keys move a handle of a column up and down
    When the property "column" of "root" is set to true
    And the user presses "Tab"
    And the user presses "Down"
    Then the property "height" of "a" is 116
    When the user presses "Right"
    Then the property "height" of "a" is 116
    When the user presses "Up"
    Then the property "height" of "a" is 100

  Scenario: Home and End take a handle as far as its pane goes
    When the user presses "Tab"
    And the user presses "End"
    Then the property "width" of "a" is 200
    When the user presses "Home"
    Then the property "width" of "a" is 50

  Scenario: Enter folds a pane up and opens it again
    When the user presses "Tab"
    And the user presses "Enter"
    And 50 milliseconds pass
    Then the property "width" of "a" is at least 51
    And the property "width" of "a" is at most 99
    When 500 milliseconds pass
    Then the property "width" of "a" is 50
    When the user presses "Enter"
    And 500 milliseconds pass
    Then the property "width" of "a" is 100

  Scenario: A folded pane's handle is lit until it opens again
    When the user presses "Tab"
    Then the property "color" of "line" is not "#0066cc"
    When the user presses "Enter"
    And 500 milliseconds pass
    Then the property "color" of "line" is "#0066cc"
    When the user presses "Enter"
    And 500 milliseconds pass
    Then the property "color" of "line" is not "#0066cc"

  Scenario: With reduced motion a pane folds at once
    Given the system setting "reduced motion" is true
    When the user presses "Tab"
    And the user presses "Enter"
    And 20 milliseconds pass
    Then the property "width" of "a" is 50
    And the property "color" of "line" is not "#0066cc"
    When 500 milliseconds pass
    Then the property "color" of "line" is "#0066cc"

  Scenario: An assistive technology moves a handle
    When an assistive technology asks the "separator" named "Resize" to increase
    Then the property "width" of "a" is 116
    When an assistive technology asks the "separator" named "Resize" to decrease
    Then the property "width" of "a" is 100

  Scenario: A drag resizes the pane at once
    When the user drags from 104, 150 to 154, 150
    Then the property "width" of "a" is 150
