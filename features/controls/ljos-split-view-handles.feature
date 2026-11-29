# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/
#   https://doc.qt.io/qt-6/qml-qtquick-controls-splitview.html
# `windowSplitter` and `collapseDuration` are Ljós's own: Qt's handles take
# no keyboard, so every scenario is `@ljos-only`.

@ljos-only
Feature: The handles of a split view that are window splitters
  Each handle of a split view that is a window splitter moves the pane it
  resizes and no other, however many there are. A fold that is running
  when something else moves a handle, or when the handles are made again,
  is put at its end at once: the pane is where the fold was taking it, its
  handle says it is folded up, and Enter opens it again. A view that stops
  being one takes back what it made each handle: Tab no longer stops at
  them and an assistive technology no longer moves them. What the author
  says a handle does when asked to move is done instead.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Controls
      Item {
        id: root
        objectName: "root"; width: 400; height: 300
        property bool three: true
        property bool splitter: true
        property bool swap: false
        property int asked: 0
        Component { id: plain; Item { implicitWidth: 8; implicitHeight: 300; Accessible.name: "Resize" } }
        Component {
          id: mine
          Item { implicitWidth: 8; implicitHeight: 300; Accessible.name: "Mine"; Accessible.onIncreaseAction: root.asked++ }
        }
        SplitView {
          objectName: "sv"; anchors.fill: parent
          windowSplitter: root.splitter
          collapseDuration: 200
          handle: root.swap ? mine : plain
          Rectangle { objectName: "a"; implicitWidth: 100; SplitView.minimumWidth: 50; SplitView.maximumWidth: 200 }
          Rectangle { objectName: "m"; visible: root.three; implicitWidth: 100; SplitView.minimumWidth: 50; SplitView.maximumWidth: 200 }
          Rectangle { objectName: "b"; SplitView.fillWidth: true }
        }
      }
      """

  Scenario: The middle handle moves the pane before it and no other
    When the user presses "Tab"
    And the user presses "Tab"
    And the user presses "Right"
    Then the property "width" of "m" is 116
    And the property "width" of "a" is 100
    When the user presses "Home"
    Then the property "width" of "m" is 50
    And the property "width" of "a" is 100

  Scenario: A fold another handle interrupts ends where it was going
    When the user presses "Tab"
    And the user presses "Enter"
    And 50 milliseconds pass
    And the user presses "Tab"
    And the user presses "Right"
    Then the property "width" of "a" is 50
    And the property "width" of "m" is 116
    When 500 milliseconds pass
    Then the property "width" of "a" is 50
    When the user presses "Shift+Tab"
    And the user presses "Enter"
    And 500 milliseconds pass
    Then the property "width" of "a" is 100
    And the property "width" of "m" is 116

  Scenario: A fold its own handle interrupts ends where it was going
    When the user presses "Tab"
    And the user presses "Enter"
    And 50 milliseconds pass
    And the user presses "Right"
    Then the property "width" of "a" is 66

  Scenario: A fold that is running when the handles are made again ends where it was going
    When the user presses "Tab"
    And the user presses "Enter"
    And 50 milliseconds pass
    And the property "swap" of "root" is set to true
    Then the property "width" of "a" is 50
    When 500 milliseconds pass
    Then the property "width" of "a" is 50

  Scenario: A view that stops being a window splitter takes it back from its handles
    When the property "three" of "root" is set to false
    And the property "splitter" of "root" is set to false
    And the user presses "Tab"
    Then the accessibility tree has no "separator" named "Resize"
    When the user presses "Right"
    Then the property "width" of "a" is 100
    When the property "splitter" of "root" is set to true
    And the user presses "Tab"
    Then the accessibility tree's focus is the "separator" named "Resize"

  Scenario: What the author says a handle does when asked to move is done instead
    When the property "three" of "root" is set to false
    And the property "swap" of "root" is set to true
    And an assistive technology asks the "separator" named "Mine" to increase
    Then the property "asked" of "root" is 1
    And the property "width" of "a" is 100
