# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#activeFocusOnTab-prop
#   https://doc.qt.io/qt-6/qml-qtquick-focusscope.html
#   https://doc.qt.io/qt-6/qtquick-input-focus.html
# Verified on Qt 6.12.1 (qmltestrunner, offscreen).

@qt-parity
Feature: Tab order through focus scopes
  A focus scope in the tab order is a stop of its own, and focusing it gives
  the focus to the item it holds focused. Shift+Tab from inside a scope
  passes over the scope, or it would hand the focus straight back; an item
  that is not a scope is still a stop when Shift+Tab leaves its children.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: root
        objectName: "root"
        property string active:
          Window.activeFocusItem ? Window.activeFocusItem.objectName : ""
        Item { objectName: "first"; activeFocusOnTab: true }
        FocusScope {
          objectName: "scope"; activeFocusOnTab: true
          Item { objectName: "held"; focus: true; activeFocusOnTab: true }
          Item { objectName: "beside"; activeFocusOnTab: true }
        }
        Item {
          objectName: "plain"; activeFocusOnTab: true
          Item { objectName: "child"; activeFocusOnTab: true }
        }
      }
      """

  Scenario: Tab stops at the scope, which gives the focus to the item it holds
    When the method "forceActiveFocus" of "first" is called
    And the user presses "Tab"
    Then the property "active" of "root" is "held"

  Scenario: Shift+Tab from the scope's focused item leaves the scope
    When the method "forceActiveFocus" of "held" is called
    And the user presses "Shift+Tab"
    Then the property "active" of "root" is "first"

  Scenario: Shift+Tab from another item in the scope leaves it too
    When the method "forceActiveFocus" of "beside" is called
    And the user presses "Shift+Tab"
    Then the property "active" of "root" is "held"
    When the user presses "Shift+Tab"
    Then the property "active" of "root" is "first"

  Scenario: Shift+Tab from a child of an item that is not a scope stops at that item
    When the method "forceActiveFocus" of "child" is called
    And the user presses "Shift+Tab"
    Then the property "active" of "root" is "plain"
