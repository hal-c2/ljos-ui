# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#enabled-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: The items of a hidden window
  Hiding a Window hides nothing inside it: the window is not on the
  screen, and its items keep the visibility they were given. Showing the
  window and hiding it again tells them nothing.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Window {
        visible: true; width: 200; height: 100
        Window {
          objectName: "win"; width: 80; height: 60
          Item {
            objectName: "page"
            property string log
            property bool seen: visible
            onVisibleChanged: log += "page:" + visible + " "
            Item {
              objectName: "leaf"
              property bool atStart
              onVisibleChanged: parent.log += "leaf:" + visible + " "
              Component.onCompleted: atStart = visible
            }
          }
        }
      }
      """

  @api-QtQuick.Item.visible @api-QtQuick.Window.visible
  Scenario: The items of a window that was never shown are visible
    Then the property "visible" of "win" is false
    And the property "visible" of "page" is true
    And the property "seen" of "page" is true
    And the property "visible" of "leaf" is true
    And the property "atStart" of "leaf" is true

  @api-QtQuick.Item.visible @api-QtQuick.Window.visible
  Scenario: The items stay visible as the window is shown and hidden again
    When the method "show" of "win" is called
    And 50 milliseconds pass
    And the method "hide" of "win" is called
    And 50 milliseconds pass
    Then the property "visible" of "win" is false
    And the property "visible" of "leaf" is true
    And the property "log" of "page" is ""

  @api-QtQuick.Item.visible
  Scenario: An item hidden inside a hidden window hides what is in it
    When the property "visible" of "page" is set to false
    Then the property "visible" of "leaf" is false
    And the property "log" of "page" is "leaf:false page:false "

  @api-QtQuick.Item.visible
  Scenario: An item shown inside a hidden window is visible at once
    When the property "visible" of "page" is set to false
    And the property "visible" of "page" is set to true
    Then the property "visible" of "leaf" is true
    And the property "seen" of "page" is true

  @api-QtQuick.Item.enabled
  Scenario: An item disabled inside a hidden window disables what is in it
    When the property "enabled" of "page" is set to false
    Then the property "enabled" of "leaf" is false

  @api-QtQuick.Item.visible @api-QtQuick.Window.visible
  Scenario: The items of a window in a hidden window are visible
    Given the QML:
      """qml
      import QtQuick
      Window {
        visible: true; width: 200; height: 100
        Window {
          Window {
            visible: true
            Item { objectName: "inner" }
          }
        }
      }
      """
    When 50 milliseconds pass
    Then the property "visible" of "inner" is true
