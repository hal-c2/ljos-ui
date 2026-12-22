# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#enabled-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#grabToImage-method
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A window declared inside an item is a window of its own
  A Window declared inside an item is not one of the item's children: it
  is a window of its own. What the item passes on to its children does
  not reach the window. Hidden or disabled, the item leaves the window's
  items visible and enabled while the window is shown, and a picture of
  one of them shows what it paints, also once it paints something else.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: root; objectName: "root"
        width: 120; height: 40; color: "#00ff00"
        function grab() { src.grabToImage(r => shot.source = r.url) }
        Item {
          id: holder; objectName: "holder"
          Window {
            visible: true; width: 20; height: 10
            Rectangle { id: src; objectName: "src"; width: 20; height: 10; color: "#ff0000" }
          }
        }
        Image { id: shot; objectName: "shot"; x: 60 }
      }
      """

  @api-QtQuick.Item.visible @api-QtQuick.Item.enabled
  Scenario Outline: The items of a shown window stay <property> when the item it is in is not
    When the property "<property>" of "holder" is set to false
    Then the property "<property>" of "src" is true

    Examples:
      | property |
      | visible  |
      | enabled  |

  @api-QtQuick.Item.grabToImage
  Scenario: A picture of an item in the window shows it while the item the window is in is hidden
    When the property "visible" of "holder" is set to false
    And 50 milliseconds pass
    And the method "grab" of "root" is called
    And 200 milliseconds pass
    Then the property "implicitWidth" of "shot" is 20
    And the pixel at 65, 5 of the window is "#ff0000"

  @api-QtQuick.Item.grabToImage @api-QtQuick.Rectangle.color
  Scenario: What an item of the window paints while the item the window is in is hidden is in its picture
    When the property "visible" of "holder" is set to false
    And 50 milliseconds pass
    And the property "color" of "src" is set to "#0000ff"
    And 50 milliseconds pass
    And the method "grab" of "root" is called
    And 200 milliseconds pass
    Then the pixel at 65, 5 of the window is "#0000ff"
