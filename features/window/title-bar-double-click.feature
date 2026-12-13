# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1288
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#startSystemMove-method

@ljos-only
Feature: A title bar of the application's own does what a double click on the system's does
  A window that draws its own title bar tells the window system when that
  title bar is double-clicked, and the window does what a double click on
  the system's title bar does there: on a Mac what its user set in System
  Settings (zoom, fill, minimize or nothing), elsewhere maximize or
  restore. It says whether there was a window system to tell.

  Scenario: A window system is told of the double click
    Given each Window has a platform window of its own
    And the QML:
      """qml
      import QtQuick
      Item {
        objectName: "root"
        Window {
          objectName: "w"
          width: 100; height: 100
          visible: true
          property var told: null
          function doubleClick() { told = titleBarDoubleClicked() }
        }
      }
      """
    When the method "doubleClick" of "w" is called
    Then the property "told" of "w" is true

  Scenario: Without a window system nothing is done
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        visible: true
        property var told: null
        function doubleClick() { told = titleBarDoubleClicked() }
      }
      """
    When the method "doubleClick" of "w" is called
    Then the property "told" of "w" is false
