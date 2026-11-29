# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#font-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#palette-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html#locale-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-control.html#font-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity @api-QtQuick.Controls.Popup.font
Feature: A popup's font, palette and locale reach what it holds
  A popup is drawn in the window's overlay, not in the item it was written
  in, but it hands its font, its palette and its locale to its content all
  the same: to its content item and to the controls and labels inside it.
  An attribute one of them sets itself stays; the others follow the popup,
  later changes too.

  Rule: A popup's font

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Popup {
            objectName: "popup"
            visible: true
            font.pixelSize: 30
            contentItem: Column {
              Label { objectName: "l"; text: "Hi" }
              Button { objectName: "b"; text: "B"; font.bold: true }
              Label { objectName: "own"; text: "Own"; font.pixelSize: 12 }
            }
          }
        }
        """

    Scenario Outline: What a popup holds takes the popup's font
      Then the property "<property>" of "<object>" is <value>

      Examples:
        | object | property       | value |
        | l      | font.pixelSize | 30    |
        | b      | font.pixelSize | 30    |
        | b      | font.bold      | true  |

    Scenario: An attribute a child sets itself wins
      Then the property "font.pixelSize" of "own" is 12

    Scenario: A later change to the popup's font reaches what it holds
      When the property "font.pixelSize" of "popup" is set to 40
      Then the property "font.pixelSize" of "l" is 40
      And the property "font.pixelSize" of "b" is 40
      And the property "font.bold" of "b" is true
      And the property "font.pixelSize" of "own" is 12

    Scenario: A later attribute reaches a child that set another
      When the property "font.italic" of "popup" is set to true
      Then the property "font.italic" of "own" is true
      And the property "font.pixelSize" of "own" is 12

  Rule: A dialog's and a menu's font

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Dialog {
            objectName: "dialog"
            visible: true
            font.pixelSize: 24
            contentItem: Column { Label { objectName: "dl"; text: "In a dialog" } }
          }
          Menu {
            objectName: "menu"
            visible: true
            font.pixelSize: 22
            MenuItem { objectName: "mi"; text: "Open" }
          }
        }
        """

    Scenario Outline: What a dialog or a menu holds takes its font
      Then the property "font.pixelSize" of "<object>" is <value>

      Examples:
        | object | value |
        | dl     | 24    |
        | mi     | 22    |

    Scenario: A later change to the dialog's font reaches what it holds
      When the property "font.pixelSize" of "dialog" is set to 18
      Then the property "font.pixelSize" of "dl" is 18

  Rule: A popup's palette and locale

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 400; height: 400
          Popup {
            objectName: "looks"
            visible: true
            palette.windowText: "red"
            palette.buttonText: "blue"
            locale: Qt.locale("de_DE")
            contentItem: Column {
              Label { objectName: "pl"; text: "Colours" }
              Button { objectName: "pb"; text: "B" }
              Button { objectName: "ownColour"; text: "C"; palette.buttonText: "green" }
            }
          }
        }
        """

    @api-QtQuick.Controls.Popup.palette
    Scenario: What a popup holds takes the popup's colours
      Then the property "palette.windowText" of "pl" is "#ff0000"
      And the property "palette.buttonText" of "pb" is "#0000ff"
      And the property "palette.buttonText" of "ownColour" is "#008000"

    @api-QtQuick.Controls.Popup.palette
    Scenario: A later colour of the popup reaches what it holds
      When the property "palette.windowText" of "looks" is set to "yellow"
      Then the property "palette.windowText" of "pl" is "#ffff00"
      And the property "palette.windowText" of "pb" is "#ffff00"

    @api-QtQuick.Controls.Popup.locale
    Scenario: A control in a popup takes the popup's locale
      Then the property "locale.name" of "pb" is "de_DE"
