# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-overlay.html#overlay-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: A window declared inside an item has an overlay of its own
  The popups of a Window are in the overlay of that Window, wherever the
  Window was declared. The overlay is as large as the window, a popup is
  placed and kept inside it, and the window it was declared in has
  another.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        width: 400; height: 300
        readonly property Item outer: root.Overlay.overlay
        readonly property Item inner: inside.Overlay.overlay
        readonly property bool own: inner !== null && inner !== outer
        readonly property bool popupIsIn: popup.contentItem.parent.parent === inner
        readonly property size innerSize: inner ? Qt.size(inner.width, inner.height) : Qt.size(0, 0)
        Window {
          objectName: "window"
          x: 100; y: 50; width: 200; height: 160; visible: true
          Item {
            id: inside
            x: 20; y: 30; width: 100; height: 100
            Popup { id: popup; objectName: "popup"; x: 7; y: 8; width: 50; height: 40 }
            Popup { objectName: "kept"; x: 500; y: 500; width: 50; height: 40; margins: 0 }
            Popup {
              objectName: "centred"; parent: Overlay.overlay; width: 50; height: 40
              x: (parent.width - width) / 2; y: (parent.height - height) / 2
            }
          }
        }
      }
      """

  @api-QtQuick.Controls.Overlay.overlay
  Scenario: The window's overlay is not that of the window it was declared in
    When 100 milliseconds pass
    Then the property "own" of "root" is true
    And the property "innerSize.width" of "root" is 200
    And the property "innerSize.height" of "root" is 160

  @api-QtQuick.Controls.Overlay.overlay
  Scenario: The overlay follows the size of its window
    When the property "width" of "window" is set to 240
    And 100 milliseconds pass
    Then the property "innerSize.width" of "root" is 240

  @api-QtQuick.Controls.Popup.x
  Scenario: A popup of the window opens in the window's overlay
    When the method "open" of "popup" is called
    And 100 milliseconds pass
    Then the property "popupIsIn" of "root" is true
    And the property "x" of "popup" is 7
    And the property "y" of "popup" is 8

  @api-QtQuick.Controls.Popup.margins
  Scenario: A popup with margins is kept inside its own window
    When the method "open" of "kept" is called
    And 100 milliseconds pass
    Then the property "x" of "kept" is 130
    And the property "y" of "kept" is 90

  @api-QtQuick.Controls.Overlay.overlay
  Scenario: A popup centred in the overlay is in the middle of its own window
    When the method "open" of "centred" is called
    And 100 milliseconds pass
    Then the property "x" of "centred" is 75
    And the property "y" of "centred" is 60
