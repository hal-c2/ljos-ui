# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
# Verified on Qt 6.12.1 (qmltestrunner, offscreen): a Shortcut a Window
# holds in a property is parented to the window, in no item, and acts while
# a modal popup is shown; one declared in the window does not.

@qt-parity
Feature: A shortcut a window holds in a property acts under a popup
  A shortcut kept in a property of the window, rather than declared in
  it, belongs to no item of the window, so no shown popup keeps it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Window {
        id: win; objectName: "win"
        width: 400; height: 400; visible: true
        property string log: ""
        property Shortcut held: Shortcut { sequence: "Ctrl+H"; onActivated: win.log += "held! " }
        Shortcut { sequence: "Ctrl+P"; onActivated: win.log += "plain! " }
        Popup { objectName: "modal"; modal: true; width: 100; height: 100 }
      }
      """

  Scenario: Under a modal popup, the window's held shortcut acts and its declared one waits
    When the method "open" of "modal" is called
    And the user presses "Ctrl+P"
    And the user presses "Ctrl+H"
    Then the property "log" of "win" is "held! "
