# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-shortcut.html#context-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#modal-prop
# Verified on Qt 6.12.1 (qmltestrunner, offscreen).

@qt-parity
Feature: A shown popup keeps the window's shortcuts to itself
  While a popup is shown, a shortcut of its window acts only when it was
  declared in the topmost shown popup. A sheet's own Back closes the sheet,
  and the Back of the window under it does nothing. A shortcut of the
  whole application still acts.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: root
        objectName: "root"
        width: 400; height: 400
        property string log: ""
        Shortcut {
          sequence: "Ctrl+K"
          onActivated: root.log += "window! "
          onActivatedAmbiguously: root.log += "window "
        }
        Shortcut { sequence: "Ctrl+P"; onActivated: root.log += "plain! " }
        Shortcut {
          sequence: "Ctrl+J"; context: Qt.ApplicationShortcut
          onActivated: root.log += "app! "
        }
        Popup {
          objectName: "modal"
          modal: true
          width: 100; height: 100
          Shortcut {
            sequence: "Ctrl+K"
            onActivated: root.log += "modal! "
            onActivatedAmbiguously: root.log += "modal "
          }
          Popup {
            objectName: "inner"
            width: 50; height: 50
            Shortcut { sequence: "Ctrl+I"; onActivated: root.log += "inner! " }
          }
        }
        Popup {
          objectName: "sheet"
          width: 100; height: 100
          Shortcut { sequence: "Ctrl+S"; onActivated: root.log += "sheet! " }
        }
      }
      """

  Scenario: A modal popup's shortcut is the only one with its key
    When the method "open" of "modal" is called
    And the user presses "Ctrl+K"
    Then the property "log" of "root" is "modal! "

  Scenario Outline: Under a shown <kind> popup, only the application's shortcuts act
    When the method "open" of "<popup>" is called
    And the user presses "Ctrl+P"
    And the user presses "Ctrl+J"
    Then the property "log" of "root" is "app! "

    Examples:
      | kind      | popup |
      | modal     | modal |
      | non-modal | sheet |

  Scenario: A popup shown above another takes the keys from it
    When the method "open" of "modal" is called
    And the method "open" of "inner" is called
    And the user presses "Ctrl+K"
    And the user presses "Ctrl+I"
    Then the property "log" of "root" is "inner! "

  Scenario: Closing the popup gives the window its shortcuts back
    When the method "open" of "sheet" is called
    And the user presses "Ctrl+S"
    And the method "close" of "sheet" is called
    And the user presses "Ctrl+P"
    Then the property "log" of "root" is "sheet! plain! "
