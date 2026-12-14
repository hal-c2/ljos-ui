# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#closePolicy-prop
# Verified on Qt 6.12.1 (qmltestrunner, offscreen): with a popup shown whose
# closePolicy is CloseOnPressOutside or CloseOnPressOutsideParent, the
# window's Ctrl+P acts; with the default policy, NoAutoClose and modal, or
# modal, it does not.

@qt-parity
Feature: A popup that does not close on Escape leaves the window its shortcuts
  Only a popup that is modal or closes on Escape keeps the window's
  shortcuts while it is shown. One that is neither, such as a hint that
  closes when the user presses beside it, lets them act.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root; objectName: "root"
        width: 400; height: 400
        property string log: ""
        Shortcut { sequence: "Ctrl+P"; onActivated: root.log += "plain! " }
        Popup { objectName: "outside"; width: 100; height: 100; closePolicy: Popup.CloseOnPressOutside }
        Popup { objectName: "parent"; width: 100; height: 100; closePolicy: Popup.CloseOnPressOutsideParent }
        Popup { objectName: "held"; modal: true; width: 100; height: 100; closePolicy: Popup.NoAutoClose }
      }
      """

  Scenario Outline: Under a popup that closes only on a press beside it, the window's shortcut acts
    When the method "open" of "<popup>" is called
    And the user presses "Ctrl+P"
    Then the property "log" of "root" is "plain! "

    Examples:
      | popup   |
      | outside |
      | parent  |

  Scenario: A modal popup keeps the window's shortcuts even when it never closes by itself
    When the method "open" of "held" is called
    And the user presses "Ctrl+P"
    Then the property "log" of "root" is ""
