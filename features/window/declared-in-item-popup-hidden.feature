# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: An open popup of a window that is not shown
  A popup can be open in a Window that is not shown. The other windows
  notice nothing of it: they keep the keyboard and their shortcuts. It has
  the keyboard once its own window is shown and gets it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Window {
        id: root; objectName: "root"
        visible: true; width: 400; height: 300
        property string log
        Item { objectName: "field"; focus: true }
        Shortcut { sequence: "Ctrl+P"; onActivated: root.log += "root " }
        Item {
          Window {
            objectName: "other"; width: 200; height: 160
            Item { objectName: "own"; focus: true }
            Popup {
              objectName: "ask"; width: 80; height: 60
              visible: true; focus: true; modal: true
              Item { objectName: "inAsk"; focus: true }
            }
          }
        }
      }
      """
    When 100 milliseconds pass

  @api-QtQuick.Controls.Popup.focus
  Scenario: The keyboard stays in the window that is shown
    Then the property "activeFocus" of "field" is true
    And the property "activeFocus" of "inAsk" is false

  @api-QtQuick.Shortcut.context
  Scenario: The shortcuts of the window that is shown act
    When the user presses "Ctrl+P"
    Then the property "log" of "root" is "root "

  @api-QtQuick.Controls.Popup.focus @api-QtQuick.Window.visible
  Scenario: Once its window is shown the popup has the keyboard
    When the property "visible" of "other" is set to true
    And 100 milliseconds pass
    Then the property "activeFocus" of "inAsk" is true
    When the method "close" of "ask" is called
    And 500 milliseconds pass
    Then the property "activeFocus" of "inAsk" is false
    And the property "activeFocus" of "field" is false

  @api-QtQuick.Controls.Popup.focus @api-QtQuick.Window.visible
  Scenario: Closed before its window is shown, it leaves the keyboard alone
    When the method "close" of "ask" is called
    And 500 milliseconds pass
    Then the property "activeFocus" of "field" is true
    When the property "visible" of "other" is set to true
    And 100 milliseconds pass
    Then the property "activeFocus" of "inAsk" is false
    And the property "activeFocus" of "field" is false
