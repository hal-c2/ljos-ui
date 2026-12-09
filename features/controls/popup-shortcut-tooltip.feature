# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-tooltip.html
# Verified on Qt 6.11.2 (qmltestrunner, offscreen): a ToolTip leaves the
# window's Ctrl+P working whether it is modal, focused or NoAutoClose;
# a Popup, a Menu and a ComboBox's popup keep it.

@qt-parity
Feature: A shown tooltip leaves the window its shortcuts
  A tooltip only describes what is under the pointer, so while one is
  shown the window's shortcuts still act. A menu is a popup like any
  other: while it is shown, the window's shortcuts wait.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        width: 400; height: 400
        property string log: ""
        Shortcut { sequence: "Ctrl+P"; onActivated: root.log += "plain" }
        ToolTip { objectName: "tooltip"; text: "hint" }
        Menu { objectName: "menu"; MenuItem { text: "one" } }
      }
      """

  Scenario Outline: Under a shown <popup>, the window's shortcut <acts>
    When the method "open" of "<popup>" is called
    And the user presses "Ctrl+P"
    Then the property "log" of "root" is "<log>"

    Examples:
      | popup   | acts         | log     |
      | tooltip | acts         | plain   |
      | menu    | does not act |         |
