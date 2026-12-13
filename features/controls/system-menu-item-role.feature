# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1286
#   https://developer.apple.com/documentation/appkit/nsresponder
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menuitem.html
#
# @ljos-only: Qt has no role that makes an item one of the system's own
# items, and the oracle has no menu bar of the system's.

@ljos-only
Feature: An item that is one of the system's own
  A MenuItem whose SystemMenu.role names one of the system's items (Cut,
  Copy, Paste, Select All, Undo, Redo, Full Screen, Minimize, Zoom, Bring
  All to Front) is done by what has the keyboard, or by the window, as
  the system's own item would be. Where the system has a menu bar of its
  own the system sends the item down its own chain first, and the item
  is chosen only when nothing there did it. Either way the item is
  triggered only when nobody does what it names.

  Rule: In the system's menu bar

    Background:
      Given the system shows menu bars of its own
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos
        ApplicationWindow {
          id: app
          objectName: "window"
          width: 200; height: 100; visible: true
          property int triggers: 0
          function focusField() { field.forceActiveFocus() }
          function focusButton() { button.forceActiveFocus() }
          menuBar: MenuBar {
            Menu {
              title: "Edit"
              MenuItem {
                text: "Select All"
                SystemMenu.role: SystemMenu.SelectAllRole
                onTriggered: app.triggers++
              }
            }
          }
          Column {
            TextField { id: field; objectName: "field"; text: "all of it" }
            Button { id: button; text: "Go" }
          }
        }
        """

    @api-Ljos.SystemMenu.role
    Scenario: What has the keyboard does the item, which is not triggered
      When the method "focusField" of "window" is called
      And the user chooses "Edit > Select All" in the system's menu bar
      Then the property "selectedText" of "field" is "all of it"
      And the property "triggers" of "window" is 0

    Scenario: With nothing to do it, the item is triggered
      When the method "focusButton" of "window" is called
      And the user chooses "Edit > Select All" in the system's menu bar
      Then the property "triggers" of "window" is 1
      And the property "selectedText" of "field" is ""

  Rule: In a menu in the window

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos
        Item {
          id: root
          objectName: "root"
          width: 300; height: 200
          property int triggers: 0
          function selectAllFromMenu() {
            field.forceActiveFocus()
            menu.open()
            all.click()
          }
          TextField { id: field; objectName: "field"; text: "all of it" }
          Menu {
            id: menu; objectName: "menu"
            MenuItem {
              id: all
              text: "Select All"
              SystemMenu.role: SystemMenu.SelectAllRole
              onTriggered: root.triggers++
            }
          }
        }
        """

    Scenario: What had the keyboard before the menu opened does the item
      When the method "selectAllFromMenu" of "root" is called
      Then the property "selectedText" of "field" is "all of it"
      And the property "triggers" of "root" is 0
      And the property "opened" of "menu" is false

  @api-Ljos.SystemMenu.role
  Rule: The window's items act on the active window

    Background:
      Given the system shows menu bars of its own
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        import Ljos
        ApplicationWindow {
          id: app
          objectName: "window"
          width: 200; height: 100; visible: true
          property int triggers: 0
          menuBar: MenuBar {
            Menu {
              title: "Window"
              MenuItem { text: "Full Screen"; SystemMenu.role: SystemMenu.FullScreenRole; onTriggered: app.triggers++ }
              MenuItem { text: "Zoom"; SystemMenu.role: SystemMenu.ZoomRole; onTriggered: app.triggers++ }
              MenuItem { text: "Minimize"; SystemMenu.role: SystemMenu.MinimizeRole; onTriggered: app.triggers++ }
              MenuItem { text: "Bring All to Front"; SystemMenu.role: SystemMenu.BringAllToFrontRole; onTriggered: app.triggers++ }
            }
          }
        }
        """

    Scenario Outline: An item puts the window in its state and back
      When the user chooses "Window > <item>" in the system's menu bar
      Then the property "visibility" of "window" is <in>
      When the user chooses "Window > <item>" in the system's menu bar
      Then the property "visibility" of "window" is 2
      And the property "triggers" of "window" is 0

      Examples:
        | item        | in |
        | Full Screen | 5  |
        | Zoom        | 4  |

    Scenario: Minimize puts the window away
      When the user chooses "Window > Minimize" in the system's menu bar
      Then the property "visibility" of "window" is 3
      And the property "triggers" of "window" is 0

    Scenario: Bring All to Front leaves the window as it is
      When the user chooses "Window > Bring All to Front" in the system's menu bar
      Then the property "visibility" of "window" is 2
      And the property "triggers" of "window" is 0
