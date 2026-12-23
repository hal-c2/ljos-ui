# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A window is no page of a StackView
  The pages of a StackView are items. A window is none: it is on the screen
  by itself, and goes by its own `visible`. The view does not take it, and
  the page it shows stays.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        objectName: "root"; width: 300; height: 200
        property string seen
        component Tool: Window { width: 20; height: 10 }
        Tool { id: tool; objectName: "tool" }
        Component { id: made; Tool { } }
        Item { id: page; objectName: "page" }
        Item { id: other; objectName: "other" }
        StackView { id: stack; objectName: "stack"; width: 200; height: 100; initialItem: page }
        StackView { objectName: "none"; width: 200; height: 100; initialItem: tool }
        function pushTool() { seen = stack.push(tool, StackView.Immediate) + " " + stack.depth }
        function pushBoth() { stack.push([other, tool, { z: 5 }], StackView.Immediate) }
        function pushMade() { stack.push(made, StackView.Immediate) }
        readonly property bool stays: stack.currentItem === page
      }
      """

  @api-QtQuick.Controls.StackView.push
  Scenario: A window that is pushed is refused, and the shown page stays
    When the method "pushTool" of "root" is called
    Then the property "seen" of "root" is "null 1"
    And the property "stays" of "root" is true
    And the property "visible" of "page" is true
    And the property "visible" of "tool" is false
    And the log has a warning matching "QML StackView: push: Tool is not supported. Must be Item or Component."

  @api-QtQuick.Controls.StackView.push
  Scenario: The properties given for a window go to no other page
    When the method "pushBoth" of "root" is called
    Then the property "z" of "other" is 0
    And the property "visible" of "tool" is false
    And the log has a warning matching "QML StackView: push: Tool is not supported. Must be Item or Component."

  @api-QtQuick.Controls.StackView.initialItem
  Scenario: A window is no initial item
    Then the property "depth" of "none" is 0
    And the property "visible" of "tool" is false
    And the log has a warning matching "QML StackView: initialItem: Tool is not supported. Must be Item or Component."

  @api-QtQuick.Controls.StackView.push
  Scenario: A component that makes a window leaves the shown page current
    When the method "pushMade" of "root" is called
    Then the property "stays" of "root" is true
    And the property "visible" of "page" is true
