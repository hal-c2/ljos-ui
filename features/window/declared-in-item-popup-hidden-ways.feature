# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html
# Verified on Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: The ways a popup of a window that is not shown asks for the keyboard
  However a popup asks for the keyboard, it gets that of its own window: the
  window that is shown keeps it until the other one is shown.

  Rule: However a popup asks for the keyboard, it gets that of its own window

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Window {
          visible: true; width: 400; height: 300
          Item { objectName: "field"; focus: true }
          Item {
            Window {
              objectName: "other"; width: 200; height: 160
              Item { objectName: "own"; focus: true }
              Popup {
                objectName: "ask"; focus: true
                Item { objectName: "inAsk"; focus: true }
              }
              Popup {
                objectName: "plain"
                Item { objectName: "inPlain"; focus: true }
              }
              Menu { objectName: "menu"; MenuItem { objectName: "cut"; text: "Cut" } }
            }
          }
        }
        """
      When 100 milliseconds pass

    @api-QtQuick.Controls.Popup.open
    Scenario: A popup opened while its window is not shown
      When the method "open" of "ask" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "field" is true
      And the property "focus" of "own" is false
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "inAsk" is true
      When the method "close" of "ask" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "inAsk" is false
      And the property "activeFocus" of "own" is false

    @api-QtQuick.Controls.Popup.forceActiveFocus
    Scenario: A popup that is given the keyboard
      When the method "open" of "plain" is called
      And the method "forceActiveFocus" of "plain" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "inPlain" is true

    @api-QtQuick.Controls.Popup.forceActiveFocus
    Scenario: A closed popup that is given the keyboard changes nothing
      When the method "open" of "plain" is called
      And 500 milliseconds pass
      And the method "close" of "plain" is called
      And 500 milliseconds pass
      And the method "forceActiveFocus" of "plain" is called
      And 100 milliseconds pass
      Then the property "activeFocus" of "field" is true
      And the property "focus" of "own" is true
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "own" is true

    @api-QtQuick.Controls.Menu.currentIndex
    Scenario: The current item of a menu
      When the method "open" of "menu" is called
      And the property "currentIndex" of "menu" is set to 0
      And 500 milliseconds pass
      Then the property "activeFocus" of "field" is true
      When the property "visible" of "other" is set to true
      And 100 milliseconds pass
      Then the property "activeFocus" of "cut" is true

  Rule: A window made later and one declared visible are no different

    @api-QtQml.Component.createObject
    Scenario: A popup open in a window made later leaves the keyboard alone
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Window {
          id: root; objectName: "root"
          visible: true; width: 400; height: 300
          function make() { later.createObject(holder) }
          Item { objectName: "field"; focus: true }
          Item { id: holder }
          Component {
            id: later
            Window {
              width: 200; height: 160
              Popup { visible: true; focus: true; Item { focus: true } }
            }
          }
        }
        """
      When 100 milliseconds pass
      And the method "make" of "root" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "field" is true

    @api-QtQuick.Window.visible
    Scenario: A popup open in a window that starts shown has the keyboard with it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Window {
          visible: true; width: 400; height: 300
          Item { objectName: "field"; focus: true }
          Item {
            Window {
              visible: true; width: 200; height: 160
              Item { objectName: "own"; focus: true }
              Popup {
                objectName: "ask"; visible: true; focus: true
                Item { objectName: "inAsk"; focus: true }
              }
            }
          }
        }
        """
      When 500 milliseconds pass
      Then the property "activeFocus" of "inAsk" is true
      And the property "activeFocus" of "field" is false
      When the method "close" of "ask" is called
      And 500 milliseconds pass
      Then the property "activeFocus" of "inAsk" is false
      And the property "activeFocus" of "own" is false
      And the property "activeFocus" of "field" is false
